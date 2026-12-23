//! Queue, persistence and lifecycle on top of the engine.
//!
//! State (settings + every download incl. segment progress) is one JSON file
//! in the app data dir, written atomically. That is what makes pause/resume
//! survive closing the app: on load, anything that was downloading comes
//! back as paused with its segments intact.

use crate::applog::{host_of, AppLog};
use crate::engine::{self, Control, Outcome, RateLimiter};
use crate::{filename_from_url, sanitize_filename, Category, Download, Settings, Status};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub type EventSink = Arc<dyn Fn(Vec<Download>) + Send + Sync>;

#[derive(Serialize, Deserialize, Default)]
struct State {
    settings: Settings,
    downloads: Vec<Download>,
}

struct Inner {
    downloads: Vec<Arc<Mutex<Download>>>,
    settings: Settings,
    controls: HashMap<String, Arc<Control>>,
}

pub struct Manager {
    pub log: Arc<AppLog>,
    inner: Mutex<Inner>,
    data_dir: PathBuf,
    limiter: Arc<RateLimiter>,
    sink: Option<EventSink>,
    last_emit: Mutex<Instant>,
    last_save: Mutex<Instant>,
    seq: AtomicU64,
}

impl Manager {
    pub fn load(data_dir: impl Into<PathBuf>, sink: Option<EventSink>) -> Arc<Manager> {
        let data_dir = data_dir.into();
        let _ = std::fs::create_dir_all(&data_dir);
        let state: State = std::fs::read(data_dir.join("state.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let downloads: Vec<Arc<Mutex<Download>>> = state
            .downloads
            .into_iter()
            .map(|mut d| {
                if d.status == Status::Downloading {
                    d.status = Status::Paused;
                }
                d.speed_bps = 0;
                Arc::new(Mutex::new(d))
            })
            .collect();
        let limiter = Arc::new(RateLimiter::new(state.settings.speed_limit_bps));
        let log = Arc::new(AppLog::new(&data_dir));
        log.info(&format!(
            "IDDM v{} mulai ({} unduhan tersimpan)",
            env!("CARGO_PKG_VERSION"),
            downloads.len()
        ));
        Arc::new(Manager {
            log,
            inner: Mutex::new(Inner {
                downloads,
                settings: state.settings,
                controls: HashMap::new(),
            }),
            data_dir,
            limiter,
            sink,
            last_emit: Mutex::new(Instant::now() - Duration::from_secs(1)),
            last_save: Mutex::new(Instant::now()),
            seq: AtomicU64::new(0),
        })
    }

    pub fn list(&self) -> Vec<Download> {
        let inner = self.inner.lock().unwrap();
        let mut out: Vec<Download> = inner
            .downloads
            .iter()
            .map(|d| d.lock().unwrap().clone())
            .collect();
        out.sort_by_key(|d| std::cmp::Reverse(d.created_at));
        out
    }

    pub fn settings(&self) -> Settings {
        self.inner.lock().unwrap().settings.clone()
    }

    pub fn update_settings(self: &Arc<Self>, settings: Settings) {
        {
            let mut inner = self.inner.lock().unwrap();
            inner.settings = settings;
        }
        self.limiter
            .limit_bps
            .store(self.settings().speed_limit_bps, Ordering::Relaxed);
        self.save();
        self.schedule();
    }

    pub fn add(
        self: &Arc<Self>,
        url: &str,
        filename: Option<String>,
        connections: u32,
        start_now: bool,
    ) -> Result<Download, String> {
        let url = url.trim().to_string();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            self.log
                .error("tambah unduhan ditolak: URL bukan http/https");
            return Err("URL harus diawali http:// atau https://".into());
        }
        let settings = self.settings();
        let filename = filename
            .map(|f| sanitize_filename(&f))
            .filter(|f| !f.is_empty() && f != "download")
            .or_else(|| filename_from_url(&url))
            .unwrap_or_else(|| "download".to_string());
        let category = Category::from_filename(&filename);
        let dir = Path::new(&settings.download_root).join(category.folder());
        let id = format!(
            "{}-{}",
            crate::now_millis(),
            self.seq.fetch_add(1, Ordering::Relaxed)
        );
        let dl = Download {
            id,
            url,
            filename,
            category,
            dir: dir.to_string_lossy().into_owned(),
            status: Status::Queued,
            total: None,
            downloaded: 0,
            speed_bps: 0,
            connections: connections.clamp(1, 32),
            segments: Vec::new(),
            error: None,
            created_at: crate::now_millis(),
            finished_at: None,
            held: !start_now,
            range_supported: None,
        };
        let snapshot = dl.clone();
        self.inner
            .lock()
            .unwrap()
            .downloads
            .push(Arc::new(Mutex::new(dl)));
        self.log.info(&format!(
            "unduhan ditambah: {} dari {} ({} koneksi{})",
            snapshot.filename,
            host_of(&snapshot.url),
            snapshot.connections,
            if start_now { "" } else { ", masuk antrian" }
        ));
        self.save();
        self.emit(true);
        self.schedule();
        Ok(snapshot)
    }

    pub fn pause(self: &Arc<Self>, id: &str) {
        let (control, target) = {
            let inner = self.inner.lock().unwrap();
            (
                inner.controls.get(id).cloned(),
                inner
                    .downloads
                    .iter()
                    .find(|d| d.lock().unwrap().id == id)
                    .cloned(),
            )
        };
        if let Some(c) = control {
            c.pause.store(true, Ordering::Relaxed);
        }
        if let Some(d) = target {
            let mut d = d.lock().unwrap();
            if matches!(d.status, Status::Downloading | Status::Queued) {
                d.status = Status::Paused;
                d.speed_bps = 0;
                d.held = false;
                self.log.info(&format!("dijeda: {}", d.filename));
            }
        }
        self.save();
        self.emit(true);
        self.schedule();
    }

    pub fn resume(self: &Arc<Self>, id: &str) {
        if let Some(d) = self.find(id) {
            let mut d = d.lock().unwrap();
            if matches!(d.status, Status::Paused | Status::Error | Status::Queued) {
                d.status = Status::Queued;
                d.held = false;
                d.error = None;
                self.log.info(&format!("dilanjutkan: {}", d.filename));
            }
        }
        self.save();
        self.emit(true);
        self.schedule();
    }

    pub fn pause_all(self: &Arc<Self>) {
        let ids: Vec<String> = self.list().iter().map(|d| d.id.clone()).collect();
        for id in ids {
            self.pause(&id);
        }
    }

    pub fn resume_all(self: &Arc<Self>) {
        let ids: Vec<String> = self
            .list()
            .iter()
            .filter(|d| matches!(d.status, Status::Paused | Status::Error))
            .map(|d| d.id.clone())
            .collect();
        for id in ids {
            self.resume(&id);
        }
    }

    pub fn remove(self: &Arc<Self>, id: &str, delete_file: bool) {
        let removed = {
            let mut inner = self.inner.lock().unwrap();
            if let Some(c) = inner.controls.get(id) {
                c.cancel.store(true, Ordering::Relaxed);
                c.pause.store(true, Ordering::Relaxed);
            }
            let pos = inner
                .downloads
                .iter()
                .position(|d| d.lock().unwrap().id == id);
            pos.map(|p| inner.downloads.remove(p))
        };
        if delete_file {
            if let Some(d) = removed {
                let path = d.lock().unwrap().file_path();
                let _ = std::fs::remove_file(path);
            }
        }
        self.save();
        self.emit(true);
        self.schedule();
    }

    pub fn find(&self, id: &str) -> Option<Arc<Mutex<Download>>> {
        let inner = self.inner.lock().unwrap();
        inner
            .downloads
            .iter()
            .find(|d| d.lock().unwrap().id == id)
            .cloned()
    }

    /// Start queued downloads while slots are free.
    fn schedule(self: &Arc<Self>) {
        loop {
            let next = {
                let inner = self.inner.lock().unwrap();
                let active = inner
                    .downloads
                    .iter()
                    .filter(|d| d.lock().unwrap().status == Status::Downloading)
                    .count() as u32;
                if active >= inner.settings.max_concurrent.max(1) {
                    return;
                }
                let mut queued: Vec<Arc<Mutex<Download>>> = inner
                    .downloads
                    .iter()
                    .filter(|d| {
                        let d = d.lock().unwrap();
                        d.status == Status::Queued && !d.held
                    })
                    .cloned()
                    .collect();
                queued.sort_by_key(|d| d.lock().unwrap().created_at);
                queued.into_iter().next()
            };
            let Some(dl) = next else { return };
            self.spawn_worker(dl);
        }
    }

    fn spawn_worker(self: &Arc<Self>, dl: Arc<Mutex<Download>>) {
        let id = {
            let mut d = dl.lock().unwrap();
            d.status = Status::Downloading;
            d.error = None;
            // Avoid clobbering an unrelated existing file on first run.
            if d.downloaded == 0 && d.segments.is_empty() {
                d.filename = dedupe_filename(Path::new(&d.dir), &d.filename);
            }
            d.id.clone()
        };
        let control = Arc::new(Control::default());
        self.inner
            .lock()
            .unwrap()
            .controls
            .insert(id.clone(), control.clone());
        self.emit(true);

        {
            let d = dl.lock().unwrap();
            self.log.info(&format!(
                "mengunduh: {} dari {}",
                d.filename,
                host_of(&d.url)
            ));
        }
        let manager = self.clone();
        std::thread::spawn(move || {
            let progress_manager = manager.clone();
            let on_progress = move || {
                progress_manager.emit(false);
                progress_manager.save_throttled();
            };
            let result = engine::download(&dl, &control, &manager.limiter, &on_progress);
            match result {
                Ok(Outcome::Done) => {
                    let d = dl.lock().unwrap();
                    manager
                        .log
                        .info(&format!("selesai: {} ({} byte)", d.filename, d.downloaded));
                }
                Ok(Outcome::Paused) => {
                    let mut d = dl.lock().unwrap();
                    if d.status == Status::Downloading {
                        d.status = Status::Paused;
                    }
                }
                Ok(Outcome::Cancelled) => {}
                Err(e) => {
                    let mut d = dl.lock().unwrap();
                    if d.status == Status::Downloading {
                        d.status = Status::Error;
                        manager.log.error(&format!("gagal: {} — {}", d.filename, e));
                        d.error = Some(e);
                    }
                }
            }
            manager.inner.lock().unwrap().controls.remove(&id);
            manager.save();
            manager.emit(true);
            manager.schedule();
        });
    }

    fn emit(&self, force: bool) {
        let Some(sink) = &self.sink else { return };
        {
            let mut last = self.last_emit.lock().unwrap();
            if !force && last.elapsed() < Duration::from_millis(200) {
                return;
            }
            *last = Instant::now();
        }
        sink(self.list());
    }

    fn save_throttled(&self) {
        {
            let mut last = self.last_save.lock().unwrap();
            if last.elapsed() < Duration::from_secs(2) {
                return;
            }
            *last = Instant::now();
        }
        self.save();
    }

    pub fn save(&self) {
        let state = {
            let inner = self.inner.lock().unwrap();
            State {
                settings: inner.settings.clone(),
                downloads: inner
                    .downloads
                    .iter()
                    .map(|d| d.lock().unwrap().clone())
                    .collect(),
            }
        };
        if let Ok(json) = serde_json::to_vec_pretty(&state) {
            let tmp = self.data_dir.join("state.json.tmp");
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(&tmp, self.data_dir.join("state.json"));
            }
        }
    }
}

fn dedupe_filename(dir: &Path, filename: &str) -> String {
    if !dir.join(filename).exists() {
        return filename.to_string();
    }
    let (stem, ext) = match filename.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (filename.to_string(), String::new()),
    };
    for n in 1..1000 {
        let candidate = format!("{stem} ({n}){ext}");
        if !dir.join(&candidate).exists() {
            return candidate;
        }
    }
    filename.to_string()
}
