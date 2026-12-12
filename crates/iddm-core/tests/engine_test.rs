//! Engine tests against a local HTTP server we control: Range support,
//! no-Range fallback, dropped connections, persistent pause/resume.

use iddm_core::manager::Manager;
use iddm_core::{Category, Settings, Status};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn payload(len: usize) -> Vec<u8> {
    (0..len).map(|i| ((i * 31 + 7) % 251) as u8).collect()
}

struct Server {
    url: String,
    range_requests: Arc<AtomicUsize>,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Range,
    NoRange,
    /// First ranged body connection dies halfway; retries must recover.
    FlakyRange,
    /// Slow drip, for pause/resume.
    SlowRange,
}

fn serve(data: Vec<u8>, mode: Mode, filename: &'static str) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let range_requests = Arc::new(AtomicUsize::new(0));
    let counter = range_requests.clone();
    let flaked = Arc::new(AtomicBool::new(false));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let data = data.clone();
            let counter = counter.clone();
            let flaked = flaked.clone();
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let range = req
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                    .and_then(|l| l.split('=').nth(1))
                    .map(|r| r.trim().to_string());

                let disposition =
                    format!("Content-Disposition: attachment; filename=\"{filename}\"\r\n");
                match (mode, range) {
                    (Mode::NoRange, _) => {
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n{disposition}Connection: close\r\n\r\n",
                            data.len()
                        );
                        let _ = stream.write_all(head.as_bytes());
                        let _ = stream.write_all(&data);
                    }
                    (_, Some(range)) => {
                        counter.fetch_add(1, Ordering::Relaxed);
                        let (a, b) = range.split_once('-').unwrap();
                        let start: usize = a.parse().unwrap_or(0);
                        let end: usize = b.parse().unwrap_or(data.len() - 1);
                        let end = end.min(data.len() - 1);
                        let slice = &data[start..=end];
                        let head = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {start}-{end}/{}\r\n{disposition}Connection: close\r\n\r\n",
                            slice.len(),
                            data.len()
                        );
                        let _ = stream.write_all(head.as_bytes());
                        if mode == Mode::FlakyRange
                            && slice.len() > 100_000
                            && !flaked.swap(true, Ordering::Relaxed)
                        {
                            // Die mid-body once.
                            let _ = stream.write_all(&slice[..slice.len() / 3]);
                            return;
                        }
                        if mode == Mode::SlowRange && slice.len() > 2 {
                            for chunk in slice.chunks(16 * 1024) {
                                if stream.write_all(chunk).is_err() {
                                    return;
                                }
                                std::thread::sleep(Duration::from_millis(25));
                            }
                        } else {
                            let _ = stream.write_all(slice);
                        }
                    }
                    (_, None) => {
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n{disposition}Connection: close\r\n\r\n",
                            data.len()
                        );
                        let _ = stream.write_all(head.as_bytes());
                        let _ = stream.write_all(&data);
                    }
                }
            });
        }
    });
    Server {
        url: format!("http://127.0.0.1:{port}/file"),
        range_requests,
    }
}

fn tempdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("iddm-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn manager_with_root(data_dir: &PathBuf, root: &PathBuf) -> Arc<Manager> {
    let m = Manager::load(data_dir.clone(), None);
    let mut s = m.settings();
    s.download_root = root.to_string_lossy().into_owned();
    m.update_settings(s);
    m
}

fn wait_status(m: &Manager, id: &str, want: Status, secs: u64) -> iddm_core::Download {
    let deadline = Instant::now() + Duration::from_secs(secs);
    loop {
        let d = m
            .list()
            .into_iter()
            .find(|d| d.id == id)
            .expect("download exists");
        if d.status == want {
            return d;
        }
        if d.status == Status::Error && want != Status::Error {
            panic!("download errored: {:?}", d.error);
        }
        assert!(
            Instant::now() < deadline,
            "timeout waiting for {want:?}, stuck at {:?}",
            d.status
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn segmented_download_lands_in_category_folder() {
    let data = payload(6 * 1024 * 1024 + 12345);
    let server = serve(data.clone(), Mode::Range, "arsip-proyek.zip");
    let base = tempdir("segmented");
    let m = manager_with_root(&base.join("data"), &base.join("IDDM"));

    let dl = m.add(&server.url, None, 4, true).unwrap();
    let done = wait_status(&m, &dl.id, Status::Done, 30);

    assert_eq!(done.filename, "arsip-proyek.zip");
    assert_eq!(done.category, Category::Compressed);
    assert_eq!(done.segments.len(), 4, "4 connections = 4 segments");
    assert!(done.segments.iter().all(|s| s.is_complete()));
    assert_eq!(done.downloaded, data.len() as u64);
    let on_disk = std::fs::read(base.join("IDDM/Compressed/arsip-proyek.zip")).unwrap();
    assert_eq!(on_disk, data);
    assert!(
        server.range_requests.load(Ordering::Relaxed) >= 5,
        "probe + segments used Range"
    );
}

#[test]
fn fallback_when_server_ignores_range() {
    let data = payload(2 * 1024 * 1024 + 777);
    let server = serve(data.clone(), Mode::NoRange, "film-pendek.mp4");
    let base = tempdir("norange");
    let m = manager_with_root(&base.join("data"), &base.join("IDDM"));

    let dl = m.add(&server.url, None, 16, true).unwrap();
    let done = wait_status(&m, &dl.id, Status::Done, 30);

    assert_eq!(done.range_supported, Some(false));
    assert_eq!(done.segments.len(), 1);
    let on_disk = std::fs::read(base.join("IDDM/Video/film-pendek.mp4")).unwrap();
    assert_eq!(on_disk, data);
}

#[test]
fn segment_retries_after_dropped_connection() {
    let data = payload(4 * 1024 * 1024);
    let server = serve(data.clone(), Mode::FlakyRange, "dataset.rar");
    let base = tempdir("flaky");
    let m = manager_with_root(&base.join("data"), &base.join("IDDM"));

    let dl = m.add(&server.url, None, 4, true).unwrap();
    wait_status(&m, &dl.id, Status::Done, 30);
    let on_disk = std::fs::read(base.join("IDDM/Compressed/dataset.rar")).unwrap();
    assert_eq!(on_disk, data);
}

#[test]
fn pause_resume_survives_restart() {
    let data = payload(8 * 1024 * 1024);
    let server = serve(data.clone(), Mode::SlowRange, "ubuntu.iso");
    let base = tempdir("resume");
    let data_dir = base.join("data");
    let root = base.join("IDDM");

    let id = {
        let m = manager_with_root(&data_dir, &root);
        let dl = m.add(&server.url, None, 4, true).unwrap();
        // Wait for real progress, then pause like closing the app would.
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let d = m.list().into_iter().find(|d| d.id == dl.id).unwrap();
            if d.downloaded > 300_000 {
                break;
            }
            assert!(Instant::now() < deadline, "no progress before pause");
            std::thread::sleep(Duration::from_millis(50));
        }
        m.pause(&dl.id);
        std::thread::sleep(Duration::from_millis(400));
        m.save();
        dl.id
    };

    // "Restart": a brand-new manager over the same data dir.
    let m = Manager::load(data_dir.clone(), None);
    let restored = m.list().into_iter().find(|d| d.id == id).unwrap();
    assert_eq!(restored.status, Status::Paused);
    assert!(restored.downloaded > 0, "segment progress persisted");
    assert!(restored.downloaded < data.len() as u64);
    assert_eq!(restored.segments.len(), 4);

    m.resume(&id);
    let done = wait_status(&m, &id, Status::Done, 60);
    assert_eq!(done.downloaded, data.len() as u64);
    let on_disk = std::fs::read(root.join("Compressed/ubuntu.iso")).unwrap();
    assert_eq!(on_disk, data);
}

#[test]
fn queue_respects_max_concurrent_and_held() {
    let data = payload(3 * 1024 * 1024);
    let server = serve(data.clone(), Mode::SlowRange, "lagu.flac");
    let base = tempdir("queue");
    let m = Manager::load(base.join("data"), None);
    let mut s: Settings = m.settings();
    s.download_root = base.join("IDDM").to_string_lossy().into_owned();
    s.max_concurrent = 1;
    m.update_settings(s);

    let a = m
        .add(&server.url, Some("satu.flac".into()), 2, true)
        .unwrap();
    let b = m
        .add(&server.url, Some("dua.flac".into()), 2, true)
        .unwrap();
    let held = m
        .add(&server.url, Some("tiga.flac".into()), 2, false)
        .unwrap();

    // Poll instead of a fixed sleep: on a fast/slow CI runner the first
    // download may not have flipped to Downloading within an arbitrary
    // delay, which made this assertion flaky.
    let deadline = Instant::now() + Duration::from_secs(20);
    let list = loop {
        let list = m.list();
        let downloading = list
            .iter()
            .filter(|d| d.status == Status::Downloading)
            .count();
        if downloading == 1 {
            break list;
        }
        assert!(
            downloading == 0 && Instant::now() < deadline,
            "max_concurrent=1 enforced, saw {downloading} downloading"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(
        list.iter().find(|d| d.id == held.id).unwrap().status,
        Status::Queued,
        "held download does not auto-start"
    );

    wait_status(&m, &a.id, Status::Done, 60);
    wait_status(&m, &b.id, Status::Done, 60);
    // Held one still waits until resumed.
    assert_eq!(
        m.list().iter().find(|d| d.id == held.id).unwrap().status,
        Status::Queued
    );
    m.resume(&held.id);
    wait_status(&m, &held.id, Status::Done, 60);
    assert!(base.join("IDDM/Music/tiga.flac").exists());
}

#[test]
fn settings_and_theme_persist() {
    let base = tempdir("settings");
    let data_dir = base.join("data");
    {
        let m = Manager::load(data_dir.clone(), None);
        let mut s = m.settings();
        s.theme_mode = "dark".into();
        s.accent = "#2563a8".into();
        s.language = "en".into();
        s.default_connections = 32;
        s.speed_limit_bps = 5 * 1024 * 1024;
        m.update_settings(s);
    }
    let m = Manager::load(data_dir, None);
    let s = m.settings();
    assert_eq!(s.theme_mode, "dark");
    assert_eq!(s.accent, "#2563a8");
    assert_eq!(s.language, "en");
    assert_eq!(s.default_connections, 32);
    assert_eq!(s.speed_limit_bps, 5 * 1024 * 1024);
}

#[test]
fn category_mapping_and_filename_safety() {
    assert_eq!(Category::from_filename("a.ZIP"), Category::Compressed);
    assert_eq!(Category::from_filename("b.mkv"), Category::Video);
    assert_eq!(Category::from_filename("c.mp3"), Category::Music);
    assert_eq!(Category::from_filename("d.pdf"), Category::Documents);
    assert_eq!(Category::from_filename("e.apk"), Category::Programs);
    assert_eq!(Category::from_filename("f.xyz"), Category::Others);
    assert_eq!(Category::Compressed.folder(), "Compressed");
    assert_eq!(iddm_core::sanitize_filename("../../etc/passwd"), "passwd");
    assert_eq!(iddm_core::sanitize_filename("a:b*c?.zip"), "a_b_c_.zip");
    assert_eq!(
        iddm_core::filename_from_url("https://x.id/files/lagu%20baru.mp3?dl=1").as_deref(),
        Some("lagu baru.mp3")
    );
}
