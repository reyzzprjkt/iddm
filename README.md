# IDDM — Indonesian Download Manager

A fast, free, open-source download manager for **Windows, Linux, macOS and Android** —
built in Indonesia, for everyone tired of "your trial has expired".

IDDM pulls each file through many connections at once (the trick that made classic
download managers feel like magic), resumes cleanly after a pause or an app restart,
and keeps your Downloads folder tidy by filing everything under `IDDM/<Category>`.

> **Bahasa Indonesia:** IDDM adalah aplikasi pengunduh gratis dan open source.
> File diunduh dengan banyak koneksi sekaligus biar ngebut, bisa dijeda dan
> dilanjutkan kapan saja (termasuk setelah aplikasi ditutup), dan otomatis
> tersimpan rapi di folder `IDDM/Compressed`, `IDDM/Video`, `IDDM/Music`,
> `IDDM/Documents`, `IDDM/Programs`, atau `IDDM/Others`. Warna dan tema
> aplikasi bisa diatur dari dalam aplikasi. Tanpa langganan, tanpa iklan.

## Features (Phase 1)

- **Multi-connection segmented downloads** — pick 4 / 8 / 16 / 32 connections per file,
  with a live per-segment progress bar so you can *see* every connection working.
- **Pause / resume that survives restarts** — segment progress is persisted to disk;
  close the app, reopen it, continue where you left off.
- **Automatic fallback** for servers that don't support HTTP Range, plus per-segment
  retries when a connection drops mid-file.
- **Queue** with a configurable number of simultaneous downloads, and a **global
  speed limit**.
- **Tidy folders** — files land in `IDDM/Compressed`, `IDDM/Video`, `IDDM/Music`,
  `IDDM/Documents`, `IDDM/Programs`, `IDDM/Others` by type. The root folder is
  configurable in Settings.
- **Themes you control** — light / dark / follow system, preset accent colors, or any
  custom color you like. Changes apply instantly and are remembered.
- **Clipboard watch** (desktop) — copy a download link and IDDM offers to grab it.
- **Completion notifications**, Indonesian + English UI.

### Roadmap

- Phase 2: browser extension (Chrome / Edge / Firefox) with automatic download
  capture, scheduled downloads, batch links, proxy support.
- Phase 3: video stream capture (public HLS/DASH), auto-shutdown when done,
  duplicate detection, auto-update.

## Tech

- **Engine:** Rust (`crates/iddm-core`) — blocking I/O on plain threads, no async
  runtime, small and fast. Fully unit/integration tested against a local HTTP server.
- **Shell:** [Tauri 2](https://tauri.app) — one codebase for desktop + Android.
- **UI:** React + TypeScript + Vite + Tailwind CSS, [Bun](https://bun.sh) as package manager.

## Development

Prerequisites: Rust (rustup), Bun, and the
[Tauri system dependencies](https://tauri.app/start/prerequisites/) for your OS.

```bash
bun install
bun run tauri dev        # run the desktop app
cargo test -p iddm-core  # engine tests
bun run build            # frontend only (demo mode in a browser)
```

Android (requires Android SDK + NDK):

```bash
bun run tauri android init
bun run tauri android build --apk --target aarch64 --target armv7
```

Release builds for Windows + Android run in GitHub Actions
(`.github/workflows/release.yml`) and are published to GitHub Releases.

## License

[MIT](LICENSE) — free to use, copy, modify and share. Just Do It. 🇮🇩
