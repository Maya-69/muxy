<div align="center">

<img src="docs/banner.jpg" alt="Muxy — Windows · Linux · Android" width="100%" />

<br/>

<p>
  <strong>A fast, minimalist cross-platform media hub &amp; peer file-transfer app.</strong><br/>
  Stream movies, series, anime, and personal videos at original quality between Windows, Linux, and Android — on local Wi-Fi or across networks via Tailscale.
</p>

<p>
  <img src="https://img.shields.io/badge/Windows_%7C_Linux_%7C_Android-000000?style=for-the-badge&logo=windows&logoColor=F1EDE1" alt="Platforms" />
  <img src="https://img.shields.io/badge/Tauri_v2-161614?style=for-the-badge&logo=tauri&logoColor=F1EDE1" alt="Tauri v2" />
  <img src="https://img.shields.io/badge/Rust-161614?style=for-the-badge&logo=rust&logoColor=F1EDE1" alt="Rust" />
  <img src="https://img.shields.io/badge/Kotlin_%2B_Compose-161614?style=for-the-badge&logo=kotlin&logoColor=F1EDE1" alt="Kotlin and Compose" />
  <img src="https://img.shields.io/badge/License-MIT-161614?style=for-the-badge&logoColor=F1EDE1" alt="MIT License" />
</p>

<p>
  <a href="https://github.com/Maya-69/muxy/releases/tag/v0.1.1">
    <img src="https://img.shields.io/badge/Download_v0.1.1-F1EDE1?style=for-the-badge&logo=github&logoColor=000000" alt="Download v0.1.1" />
  </a>
  <a href="https://maya-69.github.io/muxy/">
    <img src="https://img.shields.io/badge/Website-161614?style=for-the-badge&logo=googlechrome&logoColor=F1EDE1" alt="Muxy Website" />
  </a>
  <a href="https://github.com/Maya-69/muxy/releases">
    <img src="https://img.shields.io/badge/All_Releases-161614?style=for-the-badge&logo=rocket&logoColor=F1EDE1" alt="All Releases" />
  </a>
</p>

</div>

---

## How It Works

1. **Pick your folders** — Point each device at one or more folders tagged `Movies`, `Series`, `Anime`, or `Personal`.
2. **Pair once** — Link devices with a 6-digit PIN or portrait QR code over LAN or Tailscale.
3. **Stream or transfer** — Watch directly from any online device at original quality, or pull files into `Downloads/muxy` with crash-safe resume.
4. **Share selectively** — Generate a temporary single-item watch link (watch-only by default, optional download, expiry, and PIN lock).

```mermaid
flowchart LR
    A["Paired Device<br/>(Windows / Linux / Android)"] -->|"LAN or Tailscale<br/>HTTP 206 Range (512 KiB)"| B["Muxy Player<br/>(mpv / libmpv)"]
    A -->|"Resumable multi-connection"| C["Transfer Engine<br/>(aria2c / Foreground Service)"]
    A -->|"Isolated /s/:token route"| D["Temporary Share Link<br/>(Tailscale Funnel / zrok / LAN)"]
    B --> E["Synced LWW<br/>Watch Progress"]
```

---

## Features

- **Unified Offline-Aware Library** — Combine Movies, Series, Anime, and personal folders across all paired devices with Last-Write-Wins (LWW) watch-progress sync. Offline devices stay visible as blurred grayscale cards with clear status.
- **Lossless Direct Play** — Byte-exact HTTP `206` streaming into standalone `mpv` (bundled on Windows, bottombar OSC + JSON IPC) and `libmpv` on Android for MKV, HEVC 10-bit, multi-audio tracks, and stylized `.ass` subtitles. Includes an inline HTML5 Ambilight player on Desktop for browser-native files.
- **Fast Resumable Transfers** — Bundled `aria2c` (`1.37.0`) sidecar on Desktop and an Android Foreground Service keep downloads running in the background (`Downloads/muxy`) with bidirectional Upload/Download visibility and automatic resume across disconnects.
- **Automatic Artwork & Thumbnails** — Pure-Rust filename parser pairs with **AniList** GraphQL (no API key) and **TMDB** v3 (user-provided key), caches posters across paired peers, extracts non-black video frames with `ffmpeg`, and supports manual *Fix Match*.
- **Quick PIN & QR Pairing** — Mutual one-time pairing via 6-digit PIN or portrait QR scanner, plus automatic LAN/Tailscale presence detection with flap protection.
- **Temporary Single-Item Share Links** — Share a single local file via **Tailscale Funnel** (scoped strictly to `/s/*`), optional **`openziti/zrok`**, or **Local Wi-Fi / LAN** — with watch-only default, optional download toggle, expiry (`2h` / `24h` / `7d`), optional BLAKE3-hashed PIN, auto-remuxing for browser-incompatible audio/containers, and instant revoke.
- **Seven Built-In Themes** — Ships with **Obsidian Ice** as default alongside **Noir Cream** (pitch-black OLED &amp; vintage cream), *Midnight Gold*, *Sunset Ambient*, *Cinema Ember*, *Nordic Teal*, and *Aurora Violet* on Desktop and Android.

---

## Screenshots

<table>
  <tr>
    <td align="center"><img src="docs/screenshots/01-desktop-home.jpg" width="420" alt="Desktop Home" /><br/><sub><b>Desktop Home</b> · Hero carousel &amp; unified library</sub></td>
    <td align="center"><img src="docs/screenshots/02-desktop-transfers.png" width="420" alt="Desktop Transfers" /><br/><sub><b>Desktop Transfers</b> · Built-in aria2c &amp; live upload/download</sub></td>
  </tr>
</table>

<table>
  <tr>
    <td align="center"><img src="docs/screenshots/03-android-home.jpg" width="210" alt="Android Home" /><br/><sub><b>Android Home</b> · Continue Watching &amp; shelves</sub></td>
    <td align="center"><img src="docs/screenshots/04-android-folders.png" width="210" alt="Android Folders" /><br/><sub><b>Android Folders</b> · Multi-folder library setup</sub></td>
  </tr>
</table>

---

## Limits

| Constraint | Why |
| :--- | :--- |
| **Tailscale required off-LAN** | v1 delegates encrypted cross-network routing to Tailscale; a built-in P2P transport (`iroh`) is planned for Phase 6. |
| **No bundled TMDB API key** | Muxy never ships a shared developer key. Anime posters work out of the box via AniList; movies/TV need your own free TMDB v3 key. |
| **Unsigned `v0.1.0` pre-release** | Windows SmartScreen, Linux executable permissions, and Android unknown-sources prompts may appear until signing secrets are configured. |
| **Local items only for share links** | Temporary `/s/*` links serve files hosted on the desktop sharing them; remote-peer proxying is on the backlog. |
| **Cloudflare Quick Tunnels excluded** | Excluded due to streaming/video traffic terms. Muxy uses Tailscale Funnel (default), `zrok` (optional), or Local Wi-Fi / LAN. |
| **No GPU transcoding yet** | Playback is original-quality Direct Play (plus automatic audio/container remux on `/s/*` share links when `ffmpeg` is installed). Hardware transcoding is planned for Phase 6. |
| **Linux uses system `mpv`** | Windows installers bundle `mpv.exe`; Linux `.AppImage`/`.deb` bundle `aria2c` and use system `mpv` (or inline HTML5 fallback) if installed. |

---

## Install

Download prebuilt artifacts from the [**v0.1.1 release**](https://github.com/Maya-69/muxy/releases/tag/v0.1.1) or the [**Muxy website**](https://maya-69.github.io/muxy/):

| Platform | Artifact | Notes |
| :--- | :--- | :--- |
| **Windows (x64)** | `*_x64-setup.exe` / `*_x64_en-US.msi` | Bundles `aria2c` and `mpv`. Windows 10/11 (WebView2). |
| **Linux (amd64)** | `*.AppImage` / `*.deb` | Bundles `aria2c`. Run `chmod +x *.AppImage` before launching. Install `mpv` for full MKV/HEVC/ASS playback. |
| **Android (8.0+ / API 26+)** | `app-arm64-v8a-*.apk` *(recommended)* | ~40 MB ABI split with bundled `libmpv`. `armeabi-v7a`, `x86_64`, and `universal` APKs are also attached. |

### Required Setup

- **TMDB API Key *(optional, for Movie & TV posters)*:**
  1. Create a free account at [themoviedb.org](https://www.themoviedb.org/) and request a v3 API key under **Settings → API**.
  2. Paste it in Muxy under **Settings → Metadata → TMDB API Key** (or set `TMDB_API_KEY` in a gitignored `.env.local` for local dev).
  > Anime metadata uses the public **AniList GraphQL API** (no key required). Personal folders extract local thumbnails via `ffmpeg` / Android `MediaMetadataRetriever`.
- **Tailscale *(optional, for off-LAN access & public share links)*:**
  Install [Tailscale](https://tailscale.com/) on each device you want to reach outside your local Wi-Fi/LAN.

---

## Usage

1. Launch Muxy on two or more devices and add at least one folder under **Folders** (or **Settings** on Android).
2. Click **+ Add Device** on Desktop (shows QR + 6-digit PIN) and scan or enter the code from Android or another desktop.
3. Click any online title to **Watch** (lossless Direct Play), **Download** (resumable transfer to `Downloads/muxy`), or **Share** (temporary `/s/*` link with optional expiry & PIN).
4. Customize appearance, motion, ambient glow, and default theme under **Settings**.

### Build From Source

```bash
# Desktop sidecars (run automatically in CI & releases)
./scripts/fetch-aria2c.ps1 && ./scripts/fetch-mpv.ps1   # Windows PowerShell (or run separately in PS 5.1)
./scripts/fetch-aria2c.sh                               # Linux

# Desktop (Tauri v2 — requires Node 22+, Rust, platform WebView deps)
cd desktop && npm install && npm run tauri dev

# Android (Kotlin + Jetpack Compose — requires Android SDK & JDK 21)
cd android && ./gradlew assembleDebug
```

> On **Windows PowerShell 5.1**, run `./scripts/fetch-aria2c.ps1; ./scripts/fetch-mpv.ps1` and use `npm.cmd`.

---

## Under the Hood

```text
muxy/
├── .github/workflows/   # CI checks and tagged multi-platform release pipeline
├── android/             # Kotlin + Jetpack Compose (minSdk 26, libmpv 1.1.0, NanoHTTPD)
├── desktop/             # Tauri v2 (Rust + Axum + SQLite WAL + React 19 + Tailwind)
├── docs/                # Brand assets & future GitHub Pages docs
├── protocol/            # Shared OpenAPI v1 contract
└── scripts/             # Reproducible sidecar fetch scripts (aria2c, mpv)
```

- **Open-source foundations:** [Tauri v2](https://github.com/tauri-apps/tauri), [Axum](https://github.com/tokio-rs/axum), [rusqlite](https://github.com/rusqlite/rusqlite), [BLAKE3](https://github.com/BLAKE3-team/BLAKE3), [mpv](https://github.com/mpv-player/mpv) / [libmpv](https://github.com/jarnedemeulemeester/libmpv-android), [aria2](https://github.com/aria2/aria2) (`1.37.0`, GPLv2+ unmodified sidecar), [FFmpeg](https://ffmpeg.org/), [NanoHTTPD](https://github.com/NanoHttpd/nanohttpd), [ZXing](https://github.com/zxing/zxing), [Tailscale](https://github.com/tailscale/tailscale), and [zrok](https://github.com/openziti/zrok).
- **Security model:** Private `/api/v1/*` routes require pairing tokens and stay off Tailscale Funnel; Funnel mounts strictly to `/s`. Share PINs use constant-time BLAKE3 verification with `HttpOnly` session cookies. LAN IP selection prefers real RFC1918 addresses over Tailscale (`100.64–127.*`) and virtual TUN ranges (`198.18–19.*`).
- **Versioning & commits:** Uses [Conventional Commits](https://www.conventionalcommits.org/) and [SemVer](https://semver.org/). Pushing a `v*` tag triggers [`.github/workflows/release.yml`](.github/workflows/release.yml) to build Windows, Linux, and Android artifacts and attach them to a single GitHub Release.

See [CHANGELOG.md](CHANGELOG.md) for release notes and [TODO.md](TODO.md) for the roadmap.

---

<p align="center">
  <img src="docs/icon.png" width="48" alt="Muxy" /><br/>
  <b>Muxy</b><br/>
  <sub>Built by</sub><br/>
  <b><a href="https://github.com/Maya-69">Mayuresh Sawant</a></b> · <a href="mailto:sawantmayuresh2006@gmail.com">sawantmayuresh2006@gmail.com</a>
</p>

<p align="center">
  <sub>Licensed under the <a href="LICENSE">MIT License</a>. Bundled <code>aria2c</code> and <code>mpv</code> binaries remain under their respective upstream open-source licenses.</sub>
</p>
