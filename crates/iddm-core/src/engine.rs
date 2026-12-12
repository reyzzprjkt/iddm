//! Segmented HTTP download engine.
//!
//! Blocking I/O on plain threads (ureq) — no async runtime needed for a
//! download manager, and it keeps the binary small ("satset").
//! Each segment is one connection pulling its own byte range; progress is
//! written into the shared [`Download`] so the UI can draw live segment bars
//! and so pause/resume survives an app restart.

use crate::{filename_from_url, plan_segments, sanitize_filename, Download, Segment, Status};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CHUNK: usize = 64 * 1024;
const MAX_RETRIES: u32 = 5;
const USER_AGENT: &str = concat!(
    "IDDM/",
    env!("CARGO_PKG_VERSION"),
    " (Indonesian Download Manager)"
);

#[derive(Default)]
pub struct Control {
    pub pause: AtomicBool,
    pub cancel: AtomicBool,
}

impl Control {
    fn stopped(&self) -> bool {
        self.pause.load(Ordering::Relaxed) || self.cancel.load(Ordering::Relaxed)
    }
}

/// Global token-bucket-ish limiter shared by every connection.
/// Reserves time slots; 0 = unlimited.
pub struct RateLimiter {
    pub limit_bps: AtomicU64,
    next_free: Mutex<Instant>,
}

impl RateLimiter {
    pub fn new(limit_bps: u64) -> Self {
        RateLimiter {
            limit_bps: AtomicU64::new(limit_bps),
            next_free: Mutex::new(Instant::now()),
        }
    }

    pub fn acquire(&self, bytes: u64, control: &Control) {
        let limit = self.limit_bps.load(Ordering::Relaxed);
        if limit == 0 || bytes == 0 {
            return;
        }
        let wait = {
            let mut next = self.next_free.lock().unwrap();
            let now = Instant::now();
            let start = (*next).max(now);
            let dur = Duration::from_secs_f64(bytes as f64 / limit as f64);
            *next = start + dur;
            start.saturating_duration_since(now)
        };
        // Sleep in slices so pause/cancel stay responsive under a tight cap.
        let deadline = Instant::now() + wait;
        while Instant::now() < deadline && !control.stopped() {
            std::thread::sleep(Duration::from_millis(20).min(deadline - Instant::now()));
        }
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .user_agent(USER_AGENT)
        .build()
}

pub struct Probe {
    pub total: Option<u64>,
    pub range_supported: bool,
    pub filename: Option<String>,
}

/// One `Range: bytes=0-0` request tells us size, Range support and (often)
/// the real filename via Content-Disposition.
pub fn probe(url: &str) -> Result<Probe, String> {
    let resp = agent()
        .get(url)
        .set("Range", "bytes=0-0")
        .set("Accept-Encoding", "identity")
        .call()
        .map_err(|e| friendly_error(&e))?;
    let status = resp.status();
    let filename = resp
        .header("Content-Disposition")
        .and_then(filename_from_disposition)
        .or_else(|| filename_from_url(resp.get_url()))
        .or_else(|| filename_from_url(url));
    if status == 206 {
        let total = resp.header("Content-Range").and_then(|v| {
            v.rsplit('/')
                .next()
                .and_then(|n| n.trim().parse::<u64>().ok())
        });
        Ok(Probe {
            total,
            range_supported: true,
            filename,
        })
    } else {
        let total = resp
            .header("Content-Length")
            .and_then(|v| v.trim().parse::<u64>().ok());
        Ok(Probe {
            total,
            range_supported: false,
            filename,
        })
    }
}

fn filename_from_disposition(value: &str) -> Option<String> {
    for part in value.split(';') {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix("filename*=") {
            // RFC 5987: charset''percent-encoded
            let encoded = rest.rsplit('\'').next().unwrap_or(rest);
            return Some(sanitize_filename(&crate::percent_decode(
                encoded.trim_matches('"'),
            )));
        }
        if let Some(rest) = part.strip_prefix("filename=") {
            return Some(sanitize_filename(rest.trim_matches('"')));
        }
    }
    None
}

fn friendly_error(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, _) => format!("Server menjawab HTTP {code}"),
        ureq::Error::Transport(t) => format!(
            "Koneksi gagal: {}",
            t.message().unwrap_or("tidak diketahui")
        ),
    }
}

pub enum Outcome {
    Done,
    Paused,
    Cancelled,
}

/// Download (or resume) one file. Mutates the shared `dl` as bytes land and
/// calls `on_progress` after writes; the caller throttles UI/persistence.
/// Assumes `dl.dir`/`dl.filename` may still be provisional on first run —
/// probing fills in filename/category/total/segments before bytes flow.
pub fn download(
    dl: &Arc<Mutex<Download>>,
    control: &Arc<Control>,
    limiter: &Arc<RateLimiter>,
    on_progress: &(dyn Fn() + Send + Sync),
) -> Result<Outcome, String> {
    // Probe once (or again if we never learned the size).
    let needs_probe = {
        let d = dl.lock().unwrap();
        d.range_supported.is_none() || (d.total.is_none() && d.downloaded == 0)
    };
    if needs_probe {
        let (url, provisional) = {
            let d = dl.lock().unwrap();
            (d.url.clone(), d.filename.clone())
        };
        let p = probe(&url)?;
        let mut d = dl.lock().unwrap();
        d.range_supported = Some(p.range_supported);
        if d.total.is_none() {
            d.total = p.total;
        }
        if d.downloaded == 0 {
            if let Some(name) = p.filename {
                if provisional.is_empty() || provisional == "download" {
                    d.filename = name;
                }
            }
            d.category = crate::Category::from_filename(&d.filename);
            // dir was set from the provisional category; fix it up.
            let root = Path::new(&d.dir)
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from(&d.dir));
            d.dir = root
                .join(d.category.folder())
                .to_string_lossy()
                .into_owned();
        }
    }

    let (dir, filename, total, range_ok, connections) = {
        let d = dl.lock().unwrap();
        (
            d.dir.clone(),
            d.filename.clone(),
            d.total,
            d.range_supported.unwrap_or(false),
            d.connections,
        )
    };
    std::fs::create_dir_all(&dir).map_err(|e| format!("Tidak bisa membuat folder {dir}: {e}"))?;
    let path = Path::new(&dir).join(&filename);

    // Decide segment plan.
    {
        let mut d = dl.lock().unwrap();
        let have_plan = !d.segments.is_empty()
            && d.segments
                .iter()
                .all(|s| s.end <= total.unwrap_or(u64::MAX));
        if range_ok {
            if let Some(total) = total {
                if !have_plan || d.segments.iter().map(|s| s.len()).sum::<u64>() != total {
                    // Keep already-downloaded bytes only if plan matches;
                    // a fresh plan restarts cleanly rather than corrupting.
                    let keep =
                        have_plan && d.segments.iter().map(|s| s.len()).sum::<u64>() == total;
                    if !keep {
                        d.segments = plan_segments(total, connections);
                        d.downloaded = 0;
                    }
                }
            }
        } else if d.downloaded > 0 && !d.segments.iter().all(|s| s.is_complete()) {
            // No Range support: a partial file cannot be resumed.
            // shortcut: restart from zero; upgrade = mirror/segment cache.
            d.segments.clear();
            d.downloaded = 0;
        }
    }

    // Preallocate so segment writers can seek freely.
    {
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .open(&path)
            .map_err(|e| format!("Tidak bisa membuka {}: {e}", path.display()))?;
        if let Some(total) = total {
            if range_ok {
                file.set_len(total)
                    .map_err(|e| format!("Tidak bisa menyiapkan file: {e}"))?;
            }
        }
    }

    let speed = Arc::new(SpeedMeter::new(dl.clone()));
    let result = if range_ok && total.is_some() {
        download_segmented(dl, control, limiter, on_progress, &path, &speed)
    } else {
        download_single(dl, control, limiter, on_progress, &path, &speed)
    };
    speed.stop();

    match result {
        Ok(Outcome::Done) => {
            let mut d = dl.lock().unwrap();
            d.refresh_downloaded();
            if let Some(total) = d.total {
                if d.downloaded < total {
                    d.status = Status::Error;
                    return Err(format!(
                        "Unduhan tidak lengkap: {} dari {} byte",
                        d.downloaded, total
                    ));
                }
            }
            // Trim any preallocation slack for unknown-size downloads.
            if let Ok(f) = OpenOptions::new().write(true).open(&path) {
                let _ = f.set_len(d.downloaded);
            }
            d.status = Status::Done;
            d.speed_bps = 0;
            d.finished_at = Some(crate::now_millis());
            d.error = None;
            Ok(Outcome::Done)
        }
        Ok(other) => {
            let mut d = dl.lock().unwrap();
            d.refresh_downloaded();
            d.speed_bps = 0;
            Ok(other)
        }
        Err(e) => {
            let mut d = dl.lock().unwrap();
            d.refresh_downloaded();
            d.speed_bps = 0;
            Err(e)
        }
    }
}

use std::path::PathBuf;

fn download_segmented(
    dl: &Arc<Mutex<Download>>,
    control: &Arc<Control>,
    limiter: &Arc<RateLimiter>,
    on_progress: &(dyn Fn() + Send + Sync),
    path: &Path,
    speed: &Arc<SpeedMeter>,
) -> Result<Outcome, String> {
    let segment_count = dl.lock().unwrap().segments.len();
    let url = dl.lock().unwrap().url.clone();
    let errors: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    std::thread::scope(|scope| {
        for idx in 0..segment_count {
            let dl = dl.clone();
            let control = control.clone();
            let limiter = limiter.clone();
            let errors = errors.clone();
            let url = url.clone();
            scope.spawn(move || {
                if let Err(e) =
                    download_segment(idx, &url, path, &dl, &control, &limiter, on_progress)
                {
                    if !control.stopped() {
                        errors.lock().unwrap().push(e);
                    }
                }
            });
        }
    });
    let _ = speed;

    if control.cancel.load(Ordering::Relaxed) {
        return Ok(Outcome::Cancelled);
    }
    if control.pause.load(Ordering::Relaxed) {
        return Ok(Outcome::Paused);
    }
    let errs = errors.lock().unwrap();
    if let Some(first) = errs.first() {
        return Err(first.clone());
    }
    let d = dl.lock().unwrap();
    if d.segments.iter().all(|s| s.is_complete()) {
        Ok(Outcome::Done)
    } else {
        Err("Sebagian segmen belum selesai".into())
    }
}

fn download_segment(
    idx: usize,
    url: &str,
    path: &Path,
    dl: &Arc<Mutex<Download>>,
    control: &Arc<Control>,
    limiter: &Arc<RateLimiter>,
    on_progress: &(dyn Fn() + Send + Sync),
) -> Result<(), String> {
    let mut attempt = 0;
    loop {
        if control.stopped() {
            return Ok(());
        }
        let seg = dl.lock().unwrap().segments[idx];
        if seg.is_complete() {
            return Ok(());
        }
        match pull_range(idx, seg, url, path, dl, control, limiter, on_progress) {
            Ok(()) => return Ok(()),
            Err(e) => {
                if control.stopped() {
                    return Ok(());
                }
                attempt += 1;
                if attempt > MAX_RETRIES {
                    return Err(e);
                }
                std::thread::sleep(Duration::from_millis(400 * attempt as u64));
            }
        }
    }
}

fn pull_range(
    idx: usize,
    seg: Segment,
    url: &str,
    path: &Path,
    dl: &Arc<Mutex<Download>>,
    control: &Arc<Control>,
    limiter: &Arc<RateLimiter>,
    on_progress: &(dyn Fn() + Send + Sync),
) -> Result<(), String> {
    let from = seg.start + seg.downloaded;
    let to = seg.end - 1;
    let resp = agent()
        .get(url)
        .set("Range", &format!("bytes={from}-{to}"))
        .set("Accept-Encoding", "identity")
        .call()
        .map_err(|e| friendly_error(&e))?;
    if resp.status() != 206 {
        return Err(format!(
            "Server tidak menghormati Range (HTTP {})",
            resp.status()
        ));
    }
    let mut reader = resp.into_reader();
    let mut file = OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|e| format!("Tidak bisa menulis file: {e}"))?;
    let mut offset = from;
    let mut buf = vec![0u8; CHUNK];
    loop {
        if control.stopped() {
            return Ok(());
        }
        let remaining = seg.end - offset;
        if remaining == 0 {
            return Ok(());
        }
        let want = remaining.min(CHUNK as u64) as usize;
        let n = reader
            .read(&mut buf[..want])
            .map_err(|e| format!("Koneksi terputus: {e}"))?;
        if n == 0 {
            return Err("Koneksi terputus sebelum segmen selesai".into());
        }
        limiter.acquire(n as u64, control);
        write_at(&mut file, &buf[..n], offset)?;
        offset += n as u64;
        {
            let mut d = dl.lock().unwrap();
            d.segments[idx].downloaded = offset - seg.start;
            d.refresh_downloaded();
        }
        on_progress();
    }
}

fn download_single(
    dl: &Arc<Mutex<Download>>,
    control: &Arc<Control>,
    limiter: &Arc<RateLimiter>,
    on_progress: &(dyn Fn() + Send + Sync),
    path: &Path,
    _speed: &Arc<SpeedMeter>,
) -> Result<Outcome, String> {
    let url = dl.lock().unwrap().url.clone();
    let mut attempt = 0;
    loop {
        if control.cancel.load(Ordering::Relaxed) {
            return Ok(Outcome::Cancelled);
        }
        if control.pause.load(Ordering::Relaxed) {
            return Ok(Outcome::Paused);
        }
        match pull_single(&url, path, dl, control, limiter, on_progress) {
            Ok(()) => return Ok(Outcome::Done),
            Err(e) => {
                if control.stopped() {
                    continue;
                }
                attempt += 1;
                if attempt > MAX_RETRIES {
                    return Err(e);
                }
                // Without Range a retry restarts the file.
                {
                    let mut d = dl.lock().unwrap();
                    d.downloaded = 0;
                    d.segments.clear();
                }
                std::thread::sleep(Duration::from_millis(400 * attempt as u64));
            }
        }
    }
}

fn pull_single(
    url: &str,
    path: &Path,
    dl: &Arc<Mutex<Download>>,
    control: &Arc<Control>,
    limiter: &Arc<RateLimiter>,
    on_progress: &(dyn Fn() + Send + Sync),
) -> Result<(), String> {
    let resp = agent()
        .get(url)
        .set("Accept-Encoding", "identity")
        .call()
        .map_err(|e| friendly_error(&e))?;
    if let Some(len) = resp
        .header("Content-Length")
        .and_then(|v| v.trim().parse::<u64>().ok())
    {
        let mut d = dl.lock().unwrap();
        if d.total.is_none() {
            d.total = Some(len);
        }
    }
    let mut reader = resp.into_reader();
    let mut file = File::create(path).map_err(|e| format!("Tidak bisa menulis file: {e}"))?;
    let mut buf = vec![0u8; CHUNK];
    let mut written: u64 = 0;
    loop {
        if control.stopped() {
            return Ok(());
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Koneksi terputus: {e}"))?;
        if n == 0 {
            break;
        }
        limiter.acquire(n as u64, control);
        file.write_all(&buf[..n])
            .map_err(|e| format!("Tidak bisa menulis file: {e}"))?;
        written += n as u64;
        {
            let mut d = dl.lock().unwrap();
            d.downloaded = written;
            let total = d.total.unwrap_or(written);
            d.segments = vec![Segment {
                start: 0,
                end: total.max(written),
                downloaded: written,
            }];
        }
        on_progress();
    }
    if let Some(total) = dl.lock().unwrap().total {
        if written < total {
            return Err("Koneksi terputus sebelum file selesai".into());
        }
    }
    Ok(())
}

#[cfg(unix)]
fn write_at(file: &mut File, buf: &[u8], offset: u64) -> Result<(), String> {
    use std::os::unix::fs::FileExt;
    file.write_all_at(buf, offset)
        .map_err(|e| format!("Tidak bisa menulis file: {e}"))
}

#[cfg(windows)]
fn write_at(file: &mut File, buf: &[u8], offset: u64) -> Result<(), String> {
    use std::os::windows::fs::FileExt;
    file.seek_write(buf, offset)
        .map_err(|e| format!("Tidak bisa menulis file: {e}"))?;
    Ok(())
}

#[cfg(not(any(unix, windows)))]
fn write_at(file: &mut File, buf: &[u8], offset: u64) -> Result<(), String> {
    use std::io::{Seek, SeekFrom};
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| e.to_string())?;
    file.write_all(buf)
        .map_err(|e| format!("Tidak bisa menulis file: {e}"))
}

/// Updates `speed_bps` twice a second from the downloaded-byte delta.
struct SpeedMeter {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl SpeedMeter {
    fn new(dl: Arc<Mutex<Download>>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let handle = std::thread::spawn(move || {
            let mut last_bytes = dl.lock().unwrap().downloaded;
            let mut last_at = Instant::now();
            while !flag.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(500));
                let now = Instant::now();
                let bytes = dl.lock().unwrap().downloaded;
                let secs = now.duration_since(last_at).as_secs_f64();
                if secs > 0.0 {
                    let inst = (bytes.saturating_sub(last_bytes) as f64 / secs) as u64;
                    let mut d = dl.lock().unwrap();
                    // Light smoothing so the UI number doesn't jitter.
                    d.speed_bps = if d.speed_bps == 0 {
                        inst
                    } else {
                        (d.speed_bps * 2 + inst) / 3
                    };
                }
                last_bytes = bytes;
                last_at = now;
            }
        });
        SpeedMeter {
            stop,
            handle: Some(handle),
        }
    }

    fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for SpeedMeter {
    fn drop(&mut self) {
        self.stop();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}
