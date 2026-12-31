# Changelog

All notable changes to **Muxy** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Phase 0 repository bootstrap with OpenAPI peer protocol specification (`protocol/openapi.yaml`).
- Tauri v2 + React 19 + TypeScript + Tailwind CSS desktop scaffold (`desktop/`) for Windows (`.exe`, `.msi`) and Linux (`.AppImage`, `.deb`).
- Native Kotlin + Jetpack Compose Android scaffold (`android/`) configured for Media3 ExoPlayer, `libmpv`, and Ktor background hosting.
- GitHub Actions CI (`ci.yml`) and multi-platform release workflow (`release.yml`).
- Local environment configuration template (`.env.example`) documenting the required TMDB API key.
