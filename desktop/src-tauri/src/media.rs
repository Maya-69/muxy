use crate::models::{now_ms, MediaItem, SubtitleTrack};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

const SUBTITLE_EXTS: &[&str] = &["srt", "ass", "ssa", "vtt"];

/// Safely joins a folder root and relative path while blocking `..` traversal,
/// absolute Unix/Windows paths, and Windows drive-letter prefixes on every OS.
pub fn safe_resolve_path(folder_root: &str, relative_path: &str) -> Option<PathBuf> {
    let normalized = relative_path.replace('\\', "/");
    if normalized.starts_with('/') {
        return None;
    }
    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return None;
    }
    if normalized.split('/').any(|seg| seg == "..") {
        return None;
    }
    let rel = Path::new(relative_path);
    if rel.is_absolute() {
        return None;
    }
    for comp in rel.components() {
        if matches!(comp, Component::ParentDir | Component::RootDir | Component::Prefix(_)) {
            return None;
        }
    }
    let root = Path::new(folder_root);
    let candidate = root.join(rel);
    if let (Ok(canon_root), Ok(canon_cand)) = (root.canonicalize(), candidate.canonicalize()) {
        if !canon_cand.starts_with(&canon_root) {
            return None;
        }
        return Some(canon_cand);
    }
    Some(candidate)
}

pub fn content_type_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .as_deref()
    {
        Some("mp4") | Some("m4v") => "video/mp4",
        Some("mkv") => "video/x-matroska",
        Some("webm") => "video/webm",
        Some("mov") => "video/quicktime",
        Some("avi") => "video/x-msvideo",
        Some("ts") | Some("m2ts") => "video/mp2t",
        Some("flv") => "video/x-flv",
        Some("wmv") => "video/x-ms-wmv",
        _ => "application/octet-stream",
    }
}

/// Parses an HTTP Range header (`bytes=start-end`, `bytes=start-`, `bytes=-suffix`)
/// into inclusive `(start, end)` bounds for a file of `total_len` bytes.
pub fn parse_byte_range(header: &str, total_len: u64) -> Result<(u64, u64), ()> {
    if total_len == 0 {
        return Err(());
    }
    let spec = header.trim().strip_prefix("bytes=").ok_or(())?;
    // Support single range only for direct streaming
    let first = spec.split(',').next().ok_or(())?.trim();
    let (start_str, end_str) = first.split_once('-').ok_or(())?;
    let start_str = start_str.trim();
    let end_str = end_str.trim();

    if start_str.is_empty() {
        // Suffix range: bytes=-500
        let suffix: u64 = end_str.parse().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        let start = total_len.saturating_sub(suffix);
        Ok((start, total_len - 1))
    } else {
        let start: u64 = start_str.parse().map_err(|_| ())?;
        if start >= total_len {
            return Err(());
        }
        let end = if end_str.is_empty() {
            total_len - 1
        } else {
            let parsed: u64 = end_str.parse().map_err(|_| ())?;
            parsed.min(total_len - 1)
        };
        if end < start {
            return Err(());
        }
        Ok((start, end))
    }
}

/// Finds sidecar subtitle files matching a video's stem in the same folder.
pub fn find_sidecar_subtitles(video_path: &Path) -> Vec<SubtitleTrack> {
    let parent = match video_path.parent() {
        Some(p) => p,
        None => return Vec::new(),
    };
    let stem = match video_path.file_stem().and_then(|s| s.to_str()) {
        Some(s) => s.to_lowercase(),
        None => return Vec::new(),
    };
    let entries = match std::fs::read_dir(parent) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };

    let mut tracks = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = match path.extension().and_then(|e| e.to_str()) {
            Some(e) => e.to_lowercase(),
            None => continue,
        };
        if !SUBTITLE_EXTS.contains(&ext.as_str()) {
            continue;
        }
        let name = match path.file_stem().and_then(|s| s.to_str()) {
            Some(n) => n,
            None => continue,
        };
        if !name.to_lowercase().starts_with(&stem) {
            continue;
        }
        let suffix = name[stem.len()..].trim_matches(['.', '-', '_', ' ']);
        let label = if suffix.is_empty() {
            format!("Subtitle ({})", ext.to_uppercase())
        } else {
            format!("{suffix} ({})", ext.to_uppercase())
        };
        let id = blake3::hash(path.to_string_lossy().as_bytes()).to_hex()[..12].to_string();
        tracks.push(SubtitleTrack {
            id,
            label,
            format: ext,
            path: path.to_string_lossy().to_string(),
        });
    }
    tracks.sort_by(|a, b| a.label.cmp(&b.label));
    tracks
}

/// Converts `.srt` / `.ass` / `.ssa` to WebVTT via FFmpeg (or reads `.vtt` directly).
pub fn subtitle_to_vtt(path: &Path) -> Result<String, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    if ext == "vtt" {
        return std::fs::read_to_string(path).map_err(|e| e.to_string());
    }
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-f", "webvtt", "pipe:1"])
        .output()
        .map_err(|e| format!("ffmpeg unavailable: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Detects installed native lossless players (`mpv`, `ffplay`) for MKV/HEVC/ASS playback.
pub fn detect_external_players() -> Vec<String> {
    let mut found = Vec::new();
    for bin in ["mpv", "ffplay", "vlc"] {
        if Command::new(bin)
            .arg(if bin == "ffplay" { "-version" } else { "--version" })
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            found.push(bin.to_string());
        }
    }
    found
}

/// Launches an external native player (`mpv`, `ffplay`, or `vlc`) pointing at a Direct Play URL.
pub fn launch_external_player(player: &str, url: &str, start_ms: i64, title: &str) -> Result<(), String> {
    let start_sec = (start_ms.max(0) / 1000).to_string();
    let mut cmd = match player {
        "mpv" => {
            let mut c = Command::new("mpv");
            c.arg(format!("--force-media-title={title}"));
            if start_ms > 5000 {
                c.arg(format!("--start={start_sec}"));
            }
            c.arg("--keep-open=no").arg(url);
            c
        }
        "ffplay" => {
            let mut c = Command::new("ffplay");
            c.args(["-window_title", title, "-autoexit"]);
            if start_ms > 5000 {
                c.args(["-ss", &start_sec]);
            }
            c.arg(url);
            c
        }
        "vlc" => {
            let mut c = Command::new("vlc");
            c.arg(format!("--meta-title={title}"));
            if start_ms > 5000 {
                c.arg(format!("--start-time={start_sec}"));
            }
            c.arg(url);
            c
        }
        other => return Err(format!("Unsupported player: {other}")),
    };

    cmd.spawn()
        .map_err(|e| format!("Failed to launch {player}: {e}"))?;
    Ok(())
}

/// Helper for tests / progress logic: marks watched automatically at >= 90%.
pub fn is_watched(position_ms: i64, duration_ms: i64) -> bool {
    duration_ms > 0 && position_ms * 10 >= duration_ms * 9
}

#[allow(dead_code)]
pub fn touch_item_key(item: &MediaItem) -> (String, i64) {
    (item.canonical_key.clone(), now_ms())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_and_edge_byte_ranges() {
        assert_eq!(parse_byte_range("bytes=0-99", 1000), Ok((0, 99)));
        assert_eq!(parse_byte_range("bytes=500-", 1000), Ok((500, 999)));
        assert_eq!(parse_byte_range("bytes=-100", 1000), Ok((900, 999)));
        assert_eq!(parse_byte_range("bytes=950-5000", 1000), Ok((950, 999)));
        assert!(parse_byte_range("bytes=1000-", 1000).is_err());
        assert!(parse_byte_range("bytes=50-10", 1000).is_err());
        assert!(parse_byte_range("bytes=-0", 1000).is_err());
        assert!(parse_byte_range("items=0-10", 1000).is_err());
    }

    #[test]
    fn blocks_path_traversal() {
        assert!(safe_resolve_path("C:/Media", "../secret.txt").is_none());
        assert!(safe_resolve_path("C:/Media", "movies/../../secret.txt").is_none());
        assert!(safe_resolve_path("C:/Media", "C:/Windows/win.ini").is_none());
        assert!(safe_resolve_path("C:/Media", "Anime/Frieren/01.mkv").is_some());
    }

    #[test]
    fn detects_watched_threshold_at_90_percent() {
        assert!(!is_watched(899, 1000));
        assert!(is_watched(900, 1000));
        assert!(is_watched(1000, 1000));
        assert!(!is_watched(500, 0));
    }
}
