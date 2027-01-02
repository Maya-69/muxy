# Muxy — Things To Do & Polish Backlog

## High Priority — UI / Visual Redesign Pass
- [x] **Desktop UI Overhaul** (sidebar shell, stacked hero carousel, 6 themes with Obsidian Ice default, organized Settings, clean Devices view, standalone `mpv` with bottombar OSC + HTML5 Ambilight).
- [x] **Android UI Overhaul** (shelf-style Home with Continue Watching & category rows, full-bleed detail screen, 6 themes, crisp vector icons, clean Devices & Settings).
- [x] **Poster / Thumbnail Visuals** (TMDB/AniList cached posters & backdrops + `ffmpeg` / `MediaMetadataRetriever` video thumbnails).

## Roadmap Phases
- [x] Phase 0 — Repository bootstrap, OpenAPI contract, CI/release workflows, skeletons
- [x] Phase 1 — SQLite WAL DB, incremental BLAKE3 scanner, multi-folder picker, PIN/QR pairing, Tailscale/LAN presence
- [x] Phase 2 — Lossless HTTP `206` Range streaming, sidecar subtitle conversion, `mpv`/`libmpv` Direct Play, LWW watch-progress sync
- [x] Phase 3 — Built-in `aria2c` resumable transfers, desktop system tray, Android Foreground Service transfers (`Downloads/muxy`), bidirectional visibility
- [x] Phase 4 — Pure-Rust anime/movie/series filename parser, TMDB (local/shared key) + AniList (no key) artwork cache, manual "Fix Match", `ffmpeg` thumbnails
- [x] Phase 5 — Temporary single-item share links (`Tailscale Funnel` default + optional `zrok` + LAN fallback), watch-only/download toggle, expiry, PIN, revoke, Android ABI splits, `v0.1.0` release prep
- [ ] Phase 6 — `maya-69.github.io/muxy` site, optional GPU-idle transcoding (AMD AMF / VA-API / NVENC), optional built-in `iroh` P2P transport

## Enhancements / Nice-to-Have
- [x] Bundle `dev.jdtech.mpv:libmpv` directly inside Android app.
- [x] Live `mpv` IPC socket progress tracking on Desktop.
- [x] Portrait ZXing QR scanner on Android.
- [ ] Code signing certificates for Windows `.exe`/`.msi` & Android release keystore secrets.
- [ ] Remote-hosted item proxying for temporary share links (currently local items only).
