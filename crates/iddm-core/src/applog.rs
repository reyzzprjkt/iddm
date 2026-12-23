//! Log aplikasi sederhana: satu file `iddm.log` di folder data (sebelah
//! state.json), baris `timestamp [LEVEL] pesan`. Tanpa crate baru.
//! Rotasi: bila file melewati 1 MB, simpan ekor ~512 KB saja.
//! URL penuh tidak pernah ditulis — hanya host (query bisa berisi token).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAX_BYTES: u64 = 1024 * 1024;
const KEEP_BYTES: usize = 512 * 1024;

pub struct AppLog {
    path: PathBuf,
    lock: Mutex<()>,
}

impl AppLog {
    pub fn new(data_dir: &Path) -> AppLog {
        AppLog {
            path: data_dir.join("iddm.log"),
            lock: Mutex::new(()),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn info(&self, msg: &str) {
        self.write("INFO", msg);
    }

    pub fn error(&self, msg: &str) {
        self.write("ERROR", msg);
    }

    fn write(&self, level: &str, msg: &str) {
        let _guard = self.lock.lock().unwrap();
        self.rotate_if_needed();
        let line = format!(
            "{} [{}] {}\n",
            timestamp(crate::now_millis()),
            level,
            redact_urls(&msg.replace(['\n', '\r'], " "))
        );
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let _ = f.write_all(line.as_bytes());
        }
    }

    fn rotate_if_needed(&self) {
        let Ok(meta) = std::fs::metadata(&self.path) else {
            return;
        };
        if meta.len() <= MAX_BYTES {
            return;
        }
        let Ok(bytes) = std::fs::read(&self.path) else {
            return;
        };
        let start = bytes.len().saturating_sub(KEEP_BYTES);
        // Mulai dari awal baris berikutnya supaya tidak ada baris terpotong.
        let cut = bytes[start..]
            .iter()
            .position(|b| *b == b'\n')
            .map(|p| start + p + 1)
            .unwrap_or(bytes.len());
        let _ = std::fs::write(&self.path, &bytes[cut..]);
    }

    /// Isi log terakhir, maksimal `max_lines` baris. Kosong bila belum ada.
    pub fn tail(&self, max_lines: usize) -> String {
        let Ok(text) = std::fs::read_to_string(&self.path) else {
            return String::new();
        };
        let lines: Vec<&str> = text.lines().collect();
        let start = lines.len().saturating_sub(max_lines);
        lines[start..].join("\n")
    }
}

/// Host dari URL, tanpa skema/path/query/userinfo. "?" bila tidak terbaca.
pub fn host_of(url: &str) -> &str {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or("");
    if host.is_empty() {
        "?"
    } else {
        host
    }
}

/// Ganti URL apa pun di pesan dengan host-nya saja.
fn redact_urls(msg: &str) -> String {
    let mut out = String::with_capacity(msg.len());
    let mut rest = msg;
    loop {
        let pos = ["http://", "https://"]
            .iter()
            .filter_map(|s| rest.find(s))
            .min();
        let Some(pos) = pos else {
            out.push_str(rest);
            return out;
        };
        out.push_str(&rest[..pos]);
        let url = &rest[pos..];
        let end = url.find(char::is_whitespace).unwrap_or(url.len());
        out.push_str(host_of(&url[..end]));
        rest = &url[end..];
    }
}

/// "2026-12-23 09:11:03 UTC" dari epoch millis, tanpa crate tanggal.
fn timestamp(millis: i64) -> String {
    let secs = millis.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    // Algoritma civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC",
        tod / 3600,
        (tod % 3600) / 60,
        tod % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("iddm-log-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn writes_lines_and_tail() {
        let dir = temp_dir("write");
        let log = AppLog::new(&dir);
        log.info("aplikasi mulai");
        log.error("gagal https://user:pass@contoh.id/file.zip?token=rahasia HTTP 404");
        let tail = log.tail(200);
        assert!(tail.contains("[INFO] aplikasi mulai"), "{tail}");
        assert!(tail.contains("[ERROR] gagal contoh.id HTTP 404"), "{tail}");
        assert!(!tail.contains("rahasia"), "token bocor: {tail}");
        assert_eq!(log.tail(1).lines().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rotates_over_limit_keeping_tail() {
        let dir = temp_dir("rotate");
        let log = AppLog::new(&dir);
        let filler = "x".repeat(1024);
        for i in 0..1200 {
            log.info(&format!("baris {i} {filler}"));
        }
        let size = std::fs::metadata(log.path()).unwrap().len();
        assert!(size <= MAX_BYTES, "ukuran setelah rotasi {size}");
        let tail = log.tail(5);
        assert!(tail.contains("baris 1199"), "{tail}");
        assert!(!tail.contains("baris 0 "), "baris lama masih ada");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn timestamp_known_date() {
        // 2026-12-23T09:11:03Z
        assert_eq!(timestamp(1_798_017_063_000), "2026-12-23 09:11:03 UTC");
        assert_eq!(timestamp(0), "1970-01-01 00:00:00 UTC");
    }
}
