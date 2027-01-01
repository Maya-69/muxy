# Muxy

A fast, minimalist, cross-platform media hub for **Windows**, **Linux**, and **Android**. Stream movies, TV series, anime, and personal videos directly between your devices at original quality over LAN or **Tailscale**, browse a unified offline-aware library, and transfer files reliably in the background with **BLAKE3** resume verification.

> **Status**: Early development (`v0.1.0-alpha` / Phase 0 bootstrap).

---

## Key Features (Planned & In Progress)

- **Unified Multi-Device Library**: Combine Movies, Series, Anime, and custom personal folders across Windows, Linux, and Android with Last-Write-Wins (LWW) synced watch progress.
- **Online / Offline Awareness**: Media on active devices plays instantly; items on offline devices appear blurred and grayscale with device status and disabled Watch button.
- **Lossless Direct Play**: Byte-exact HTTP `206` Range streaming with embedded `libmpv` + Media3 ExoPlayer for MKV, HEVC 10-bit, AV1, and stylized anime `.ass` subtitles.
- **Fast Resumable Transfers**: Adaptive chunked transfers verified with **BLAKE3** that run in the background (desktop system tray + Android Foreground Service) and survive disconnects, sleep, or restarts.
- **Multiple Folders per Device**: Point to any number of folders tagged as `Movies`, `Series`, `Anime`, or `Personal / Custom`. Defaults downloads to `Downloads/muxy`.
- **6-Digit PIN & QR Pairing**: One-time mutual pairing between trusted devices over Tailscale.
- **Temporary Single-Item Share Links**: Scoped expiring links (watch-only by default, optional download, optional PIN) via **Tailscale Funnel** (default) or **`openziti/zrok`** (optional).
- **Cross-Platform Installers**: Automated GitHub Actions releases for Windows (`.exe`, `.msi`), Linux (`.AppImage`, `.deb`), and Android (`.apk`).

---

## Required API Keys & Setup

### TMDB API Key (Required for Movies & TV Posters)
Muxy **does not ship** with an embedded TMDB API key. To fetch Movie and TV Series posters, backdrops, ratings, and episode metadata:

1. Create a free account at [themoviedb.org](https://www.themoviedb.org/).
2. Go to **Settings -> API** and request a Developer API key (v3 auth).
3. Provide the key in either way:
   - Enter it inside the app under **Settings -> Metadata -> TMDB API Key** (recommended for end users).
   - Or copy `.env.example` to `.env.local` (gitignored) and set `TMDB_API_KEY=<your_key>` for local development.

> **Anime metadata** uses the public **AniList GraphQL API** and requires **no API key**.
> **Personal / Custom folders** skip online scraping and generate local thumbnails using `ffmpeg`.

### Tailscale (Required for Remote / Off-LAN Access in v1)
Install [Tailscale](https://tailscale.com/) on each device you want to connect outside your local Wi-Fi/LAN. Muxy wraps networking behind a `TransportProvider` interface so alternate P2P transports (such as `iroh`) can be added later.

---

## Repository Structure

```text
muxy/
├── .github/workflows/   # CI and tagged multi-platform release workflows
├── docs/                # Placeholder for future GitHub Pages site
├── protocol/            # OpenAPI v1 contract shared by Desktop and Android
├── desktop/             # Tauri v2 (Rust + React 19 + TS + Tailwind)
└── android/             # Kotlin + Jetpack Compose (Android Studio)
```

---

## Open-Source Building Blocks

Muxy wraps proven open-source software rather than reinventing core infrastructure:

- [Tauri v2](https://github.com/tauri-apps/tauri) — lightweight Windows & Linux desktop shell
- [libmpv](https://github.com/mpv-player/mpv) & [libmpv-android](https://github.com/jarnedemeulemeester/libmpv-android) — lossless playback & `.ass` subtitle rendering
- [AndroidX Media3](https://github.com/androidx/media) — native Android ExoPlayer engine
- [FFmpeg / ffprobe](https://ffmpeg.org/) — media probing & personal video thumbnails
- [BLAKE3](https://github.com/BLAKE3-team/BLAKE3) — fast chunk-level transfer verification
- [Anitomy](https://github.com/erengy/anitomy) — anime filename parsing
- [Tailscale](https://github.com/tailscale/tailscale) & [zrok](https://github.com/openziti/zrok) — encrypted mesh & optional temporary share links

---

## Development Prerequisites

- **Desktop (Windows/Linux)**: Node.js 20+, Rust (`rustup`), plus platform build deps (Windows: Visual Studio C++ Build Tools & WebView2; Linux: WebKitGTK/GTK dev packages).
- **Android**: Android Studio with Android SDK & JDK 17/21.
- **Optional CLI tools**: `ffmpeg`, `ffprobe`, `tailscale`, `zrok`.

```bash
# Fetch built-in aria2c sidecar (Windows / Linux) — runs automatically in CI & releases
./scripts/fetch-aria2c.ps1   # Windows PowerShell
./scripts/fetch-aria2c.sh    # Linux

# Desktop frontend dev
cd desktop && npm install && npm run dev

# Desktop Tauri build (requires Rust + C++ Build Tools)
cd desktop && npm run tauri dev

# Android debug build
cd android && ./gradlew assembleDebug
```

---

## Third-Party Bundled Tools

Desktop releases bundle an unmodified [aria2](https://github.com/aria2/aria2) (`aria2c` 1.37.0, GPLv2+) sidecar binary for resumable multi-connection HTTP transfers.

## Versioning & Commits

This repository uses [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `perf:`, `chore:`, `ci:`) and [Semantic Versioning](https://semver.org/). Pushing a tag matching `v*` triggers `.github/workflows/release.yml` to build and attach Windows, Linux, and Android installers.

## License

[MIT](LICENSE)
