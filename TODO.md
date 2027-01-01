# Muxy — Things To Do & Polish Backlog

## High Priority — UI / Visual Redesign Pass
- [ ] **Desktop UI Overhaul** (polish closely to design references):
  - Rich hero carousel with real backdrop fades, right-side **Continue Watching** rail, genre filter pills, horizontal poster carousels, and clean typography/spacing.
  - Proper **Movie/Anime Detail View** with full-bleed backdrop, device source switcher pill, episode grid, and crisp pill action buttons (`Watch`, `Download`, `Share Link`, `Open Folder`).
  - Smooth transitions, skeleton loading states, and custom scrollbar/titlebar polish.
- [ ] **Android UI Overhaul** (polish closely to mobile reference):
  - Proper Material vector icons in floating bottom pill nav & frosted circular header actions.
  - Tactile rounded hero card with artwork backdrop fade, swipeable carousel, and polished detail bottom-sheet/screen.
- [x] **Poster / Thumbnail Visuals** (arrived in Phase 4):
  - Replace gradient placeholder cards with cached TMDB/AniList posters & backdrops + `ffmpeg` video thumbnails for personal folders.

## Roadmap Phases
- [x] Phase 0 — Repository bootstrap, OpenAPI contract, CI/release workflows, skeletons
- [x] Phase 1 — SQLite WAL DB, incremental BLAKE3 scanner, multi-folder picker, PIN/QR pairing, Tailscale/LAN presence
- [x] Phase 2 — Lossless HTTP `206` Range streaming, sidecar subtitle conversion, in-app playback + external `mpv`/`ffplay`, LWW watch-progress sync
- [x] Phase 3 — Adaptive parallel chunked transfer engine + BLAKE3 crash resume, desktop system tray, Android Foreground Service transfers (`Downloads/muxy`)
- [x] Phase 4 — Pure-Rust anime/movie/series filename parser, TMDB (local key) + AniList (no key) artwork cache, manual "Fix Match", `ffmpeg` thumbnails for Personal folders
- [ ] Phase 5 — Temporary single-item share links (`Tailscale Funnel` default + optional `zrok`), watch-only/download toggle, expiry, PIN, revoke, `v0.1.0` GitHub Release
- [ ] Phase 6 — `maya-69.github.io/muxy` site, optional GPU-idle transcoding (AMD AMF / VA-API / NVENC), optional built-in `iroh` P2P transport

## Enhancements / Nice-to-Have
- [ ] Bundle `dev.jdtech.mpv:libmpv` directly inside Android app (currently uses Media3 ExoPlayer + external `mpv`/`VLC` intent fallback).
- [ ] Live `mpv` IPC socket progress tracking on Desktop when watching via external `mpv`.
- [ ] CameraX + ZXing QR scanner on Android (currently generates QR codes + accepts manual IP/PIN).
- [ ] Code signing certificates for Windows `.exe`/`.msi` (and optional `.msix`) & Android release keystore secrets.
