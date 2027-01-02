# Changelog

All notable changes to **Muxy** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
