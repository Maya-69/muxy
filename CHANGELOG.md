# Changelog

All notable changes to **Muxy** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1] - 2027-01-01

### Added
- **Brand Identity & Website**: Added user mascot logo across Windows, Linux, and Android (adaptive + monochrome themed + notification icons), custom vintage script `muxy` wordmark, **Noir Cream** selectable theme (`#000000` OLED + `#F1EDE1` cream), real README screenshots, and a minimalist GitHub Pages site (`docs/index.html`).
- **Grouped Series/Anime & Detail Pages**: Grouped duplicate episode cards into single show cards on Desktop with episode counts, direct hover play, and a sleek new `SeriesDetailView` (backdrop, poster, collapsible synopsis, season/range filters, search, sort, 2-column episode cards).
- **Theater Player Overhaul**: Redesigned Desktop `TheaterPlayerView` with a scrollable right-hand Episodes panel (full width for standalone videos), `Autoplay` / `Auto Next` toggles, `Prev` / `Next` episode buttons, `Share`, `Download`, and instant open loading state.
- **Customizable Save Paths & Advanced Settings**: Added editable Download Folder picker (Desktop) / subfolder setting (Android) plus an **Advanced** settings tab with warning banner, parallel transfer streams, HTTP chunk size, heartbeat interval, `mpv` hwdec/extra flags, auto-next, auto-enrich toggles, and one-click Reset to Defaults.

### Fixed
- Aligned Desktop hero carousel arrows cleanly beside pagination dots and added a prominent **Continue Watching** shelf on Home.
- Fixed Android hierarchical system Back button navigation (`BackHandler`) so Back steps up through Settings, Detail, and sub-tabs instead of exiting the app.
- Fixed Android episode pills showing `•` dots by parsing `Episode XX` / `SxxExx` / ` - XX` patterns with range tabs and proper `widthIn(min = 48.dp)` chips.
- Upgraded Rust & Android filename parsers (`Dual-Audio`, `Opus 5 1`, dots, `Season N`, `Episode XX`, screen recording detection), added per-series lookup caching (20× faster enrichment), season-aware AniList queries, and automatic category detection (`Anime` / `Series` / `Movies` / `Personal`).
- Eliminated click-to-play UI stall with instant view opening and an `800ms` timeout cap on remote subtitle probing.

## [0.1.0] - 2027-01-01

### Added
- **Phase 5 — Temporary Share Links & Release Prep**:
  - Pluggable public share provider engine (`Tailscale Funnel` default scoped strictly to `/s/*`, optional `openziti/zrok`, plus instant `LAN / Tailnet Direct` fallback; Cloudflare Quick Tunnels excluded).
  - Single-item share modal & `Shares` management tab on Desktop with watch-only default (`controlsList="nodownload"` + `403` on `/download`), optional allow-download toggle, expiry (`2h` / `24h` / `7d`), optional BLAKE3-hashed PIN gate with `HttpOnly` session cookie, view counter, and instant revoke (auto-stops tunnel when no active shares remain).
  - Android Gradle ABI splits (`arm64-v8a`, `armeabi-v7a`, `x86_64`, plus universal APK) and singleton `MuxyDb.getInstance()` to eliminate concurrent SQLite WAL lock warnings.
- **UI Overhaul (Desktop & Android)**:
  - Desktop sidebar shell, stacked hero carousel, 6 customizable palettes (*Obsidian Ice* default), organized `Settings`, clean paired-only `Devices` view with `+ Add Device` modal, inline HTML5 Ambilight theater player, and standalone `mpv` with bottombar OSC.
  - Native Android shelf-style Home layout with `Continue Watching`, `Recently Added`, and category rows (`Movies`, `Series`, `Anime`, `Personal`) with `View All` filtering, full-bleed detail screen, 6 switchable themes, and clean `Devices` / `Settings` screens.
- **Phase 4 — Metadata & Artwork**: Pure-Rust filename parser, AniList GraphQL + local/shared TMDB v3 metadata & poster caching, `ffmpeg` non-black frame thumbnails, and manual Fix Match.
- **Phase 3 — Fast Resumable Transfers**: Built-in `aria2c` sidecar on Desktop, Android foreground `MuxyTransferService` (`Downloads/muxy`), bidirectional Upload/Download visibility, and system tray hosting.
- **Phase 2 — Lossless Streaming**: HTTP `206` byte-range streaming (512 KiB chunks on both Axum & NanoHTTPD), `mpv v0.42.0` + `libmpv 1.1.0`, sidecar WebVTT subtitles, and LWW watch-progress sync.
- **Phase 1 — Foundation**: SQLite WAL DB, incremental BLAKE3 scanner, multi-folder picker, portrait QR & 6-digit PIN pairing, Tailscale/LAN presence with TTL flap protection.
- **Phase 0 — Bootstrap**: OpenAPI peer protocol (`protocol/openapi.yaml`), Tauri v2 + React 19 desktop, Kotlin + Compose Android, and GitHub Actions CI/release workflows.
