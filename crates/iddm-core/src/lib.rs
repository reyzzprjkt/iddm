//! IDDM core: types, categories, settings. The download engine lives in
//! [`engine`], queueing + persistence in [`manager`]. No Tauri dependency
//! here so the engine is testable (and reusable) on its own.

pub mod applog;
pub mod engine;
pub mod manager;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Category {
    Compressed,
    Video,
    Music,
    Documents,
    Programs,
    Others,
}

impl Category {
    /// Folder name under the IDDM root, e.g. `IDDM/Compressed`.
    pub fn folder(self) -> &'static str {
        match self {
            Category::Compressed => "Compressed",
            Category::Video => "Video",
            Category::Music => "Music",
            Category::Documents => "Documents",
            Category::Programs => "Programs",
            Category::Others => "Others",
        }
    }

    pub fn from_filename(name: &str) -> Category {
        let ext = name
            .rsplit('.')
            .next()
            .filter(|e| *e != name)
            .unwrap_or("")
            .to_ascii_lowercase();
        match ext.as_str() {
            "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" | "iso" | "img" => {
                Category::Compressed
            }
            "mp4" | "mkv" | "avi" | "mov" | "webm" | "flv" | "wmv" | "m4v" | "3gp" | "ts" => {
                Category::Video
            }
            "mp3" | "flac" | "wav" | "ogg" | "m4a" | "aac" | "opus" | "wma" => Category::Music,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "txt" | "md"
            | "epub" | "csv" | "rtf" => Category::Documents,
            "exe" | "msi" | "apk" | "dmg" | "pkg" | "deb" | "rpm" | "appimage" | "bin" | "run" => {
                Category::Programs
            }
            _ => Category::Others,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Queued,
    Downloading,
    Paused,
    Done,
    Error,
}

/// One byte range of the file, pulled by its own connection.
/// `end` is exclusive; `downloaded` counts bytes already on disk.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Segment {
    pub start: u64,
    pub end: u64,
    pub downloaded: u64,
}

impl Segment {
    pub fn len(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }
    pub fn is_complete(&self) -> bool {
        self.downloaded >= self.len()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub id: String,
    pub url: String,
    pub filename: String,
    pub category: Category,
    /// Absolute folder the file lands in (`<root>/IDDM/<Category>` shape:
    /// root already ends with `IDDM` by default).
    pub dir: String,
    pub status: Status,
    pub total: Option<u64>,
    pub downloaded: u64,
    pub speed_bps: u64,
    pub connections: u32,
    pub segments: Vec<Segment>,
    pub error: Option<String>,
    pub created_at: i64,
    pub finished_at: Option<i64>,
    /// Queued but not auto-started ("Masuk Antrian" while slots are free).
    #[serde(default)]
    pub held: bool,
    /// Whether the server proved it supports HTTP Range. `None` = not probed.
    #[serde(default)]
    pub range_supported: Option<bool>,
}

impl Download {
    pub fn file_path(&self) -> PathBuf {
        PathBuf::from(&self.dir).join(&self.filename)
    }
    pub fn refresh_downloaded(&mut self) {
        if !self.segments.is_empty() {
            self.downloaded = self.segments.iter().map(|s| s.downloaded).sum();
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Folder that contains the category subfolders. Defaults to
    /// `~/Downloads/IDDM` so downloads never litter the Downloads folder.
    pub download_root: String,
    pub default_connections: u32,
    pub max_concurrent: u32,
    /// Global speed cap in bytes/sec. 0 = unlimited.
    pub speed_limit_bps: u64,
    /// "light" | "dark" | "system"
    pub theme_mode: String,
    /// Accent color as #rrggbb. Default: Indonesian red.
    pub accent: String,
    /// "id" | "en"
    pub language: String,
    pub clipboard_watch: bool,
    pub notifications: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            download_root: default_download_root().to_string_lossy().into_owned(),
            default_connections: 16,
            max_concurrent: 3,
            speed_limit_bps: 0,
            theme_mode: "system".into(),
            accent: "#0b82ff".into(),
            language: "id".into(),
            clipboard_watch: true,
            notifications: true,
        }
    }
}

pub fn default_download_root() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        return PathBuf::from("/storage/emulated/0/Download/IDDM");
    }
    #[cfg(not(target_os = "android"))]
    {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        home.join("Downloads").join("IDDM")
    }
}

/// Strip path separators and characters Windows forbids; never empty.
pub fn sanitize_filename(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = base
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') || (c as u32) < 0x20 {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').trim();
    if trimmed.is_empty() {
        "download".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Best-effort filename from a URL path (percent-decoded).
pub fn filename_from_url(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let last = path.rsplit('/').next().unwrap_or("");
    if last.is_empty() || !last.contains('.') {
        return None;
    }
    Some(sanitize_filename(&percent_decode(last)))
}

pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Split `total` bytes into at most `connections` segments, each at least
/// ~1 MiB so tiny files don't spawn silly numbers of connections.
pub fn plan_segments(total: u64, connections: u32) -> Vec<Segment> {
    if total == 0 {
        return vec![Segment {
            start: 0,
            end: 0,
            downloaded: 0,
        }];
    }
    let max_by_size = (total / (1024 * 1024)).max(1);
    let n = (connections as u64).clamp(1, 32).min(max_by_size).max(1);
    let chunk = total.div_ceil(n);
    let mut segs = Vec::new();
    let mut start = 0;
    while start < total {
        let end = (start + chunk).min(total);
        segs.push(Segment {
            start,
            end,
            downloaded: 0,
        });
        start = end;
    }
    segs
}
