use crate::models::{now_ms, MediaItem, ScanReport, SharedFolder};
use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

const SAMPLE_SIZE: usize = 1024 * 1024; // 1 MiB
const VIDEO_EXTENSIONS: &[&str] = &[
    "mkv", "mp4", "m4v", "mov", "avi", "webm", "ts", "m2ts", "flv", "wmv",
];

pub fn is_video_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| VIDEO_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
        .unwrap_or(false)
}

/// Computes a fast content fingerprint in < 5ms for multi-GB media files:
/// BLAKE3(size_le_bytes + first 1 MiB + middle 1 MiB + last 1 MiB).
pub fn compute_fast_hash(path: &Path, size_bytes: u64) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(&size_bytes.to_le_bytes());

    let mut buf = vec![0u8; SAMPLE_SIZE];
    let read_chunk = |f: &mut File, offset: u64, b: &mut [u8], h: &mut blake3::Hasher| -> std::io::Result<()> {
        f.seek(SeekFrom::Start(offset))?;
        let n = f.read(b)?;
        if n > 0 {
            h.update(&b[..n]);
        }
        Ok(())
    };

    if size_bytes <= (SAMPLE_SIZE as u64) * 3 {
        let mut read_total = 0u64;
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            read_total += n as u64;
            if read_total >= size_bytes {
                break;
            }
        }
    } else {
        read_chunk(&mut file, 0, &mut buf, &mut hasher)?;
        let mid = (size_bytes / 2).saturating_sub((SAMPLE_SIZE / 2) as u64);
        read_chunk(&mut file, mid, &mut buf, &mut hasher)?;
        let tail = size_bytes.saturating_sub(SAMPLE_SIZE as u64);
        read_chunk(&mut file, tail, &mut buf, &mut hasher)?;
    }

    Ok(hasher.finalize().to_hex().to_string())
}

/// Clean display title fallback retained for legacy callers/tests (main scanner uses `parser::parse_media_filename`).
#[allow(dead_code)]
pub fn clean_title(file_name: &str) -> String {
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);

    let mut s = stem.replace(['.', '_'], " ");
    // Strip leading [ReleaseGroup] tags
    while s.trim_start().starts_with('[') {
        if let Some(end) = s.find(']') {
            s = s[end + 1..].to_string();
        } else {
            break;
        }
    }
    let cleaned = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        stem.to_string()
    } else {
        cleaned
    }
}

pub fn stable_item_id(folder_id: &str, relative_path: &str) -> String {
    let mut h = blake3::Hasher::new();
    h.update(folder_id.as_bytes());
    h.update(b"::");
    h.update(relative_path.replace('\\', "/").as_bytes());
    h.finalize().to_hex()[..24].to_string()
}

pub fn scan_folder(
    folder: &SharedFolder,
    existing: &std::collections::HashMap<String, (i64, i64, String)>, // relative_path -> (size, mtime, fast_hash)
) -> (Vec<MediaItem>, Vec<String>, usize, Vec<String>) {
    let root = Path::new(&folder.path);
    let mut upserts = Vec::new();
    let mut seen_paths = HashSet::new();
    let mut skipped = 0usize;
    let mut errors = Vec::new();
    let timestamp = now_ms();

    if !root.exists() || !root.is_dir() {
        errors.push(format!("Folder unavailable: {}", folder.path));
        return (upserts, Vec::new(), skipped, errors);
    }

    for entry in WalkDir::new(root).follow_links(false) {
        let entry = match entry {
            Ok(e) => e,
            Err(err) => {
                errors.push(err.to_string());
                continue;
            }
        };
        if !entry.file_type().is_file() || !is_video_file(entry.path()) {
            continue;
        }

        let rel = match entry.path().strip_prefix(root) {
            Ok(p) => p.to_string_lossy().replace('\\', "/"),
            Err(_) => continue,
        };
        seen_paths.insert(rel.clone());

        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(err) => {
                errors.push(format!("{rel}: {err}"));
                continue;
            }
        };
        let size_bytes = meta.len() as i64;
        let mtime_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);

        if let Some((prev_size, prev_mtime, _)) = existing.get(&rel) {
            if *prev_size == size_bytes && *prev_mtime == mtime_ms {
                skipped += 1;
                continue;
            }
        }

        let fast_hash = match compute_fast_hash(entry.path(), meta.len()) {
            Ok(h) => h,
            Err(err) => {
                errors.push(format!("{rel}: {err}"));
                continue;
            }
        };
        let file_name = entry
            .path()
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&rel);
        let parsed = crate::parser::parse_media_filename(file_name, folder.category);
        let auto_category = crate::parser::infer_category(&parsed, folder.category, None, false);
        let title = parsed.title;
        let container = entry
            .path()
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase());

        upserts.push(MediaItem {
            id: stable_item_id(&folder.id, &rel),
            canonical_key: format!("hash:{}", &fast_hash[..24.min(fast_hash.len())]),
            folder_id: folder.id.clone(),
            relative_path: rel,
            title,
            category: auto_category,
            size_bytes,
            mtime_ms,
            fast_hash,
            container,
            updated_at_ms: timestamp,
            year: parsed.year,
            season: parsed.season,
            episode: parsed.episode,
            tmdb_id: None,
            anilist_id: None,
            rating: None,
            overview: None,
            genres: Vec::new(),
            poster_url: None,
            backdrop_url: None,
            thumbnail_url: None,
            match_source: None,
            metadata_locked: false,
        });
    }

    let removed_ids: Vec<String> = existing
        .keys()
        .filter(|rel| !seen_paths.contains(*rel))
        .map(|rel| stable_item_id(&folder.id, rel))
        .collect();

    (upserts, removed_ids, skipped, errors)
}

pub fn empty_report() -> ScanReport {
    ScanReport {
        folders_scanned: 0,
        added_or_updated: 0,
        skipped_unchanged: 0,
        removed: 0,
        duration_ms: 0,
        errors: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::FolderCategory;

    #[test]
    fn cleans_anime_and_movie_titles() {
        assert_eq!(
            clean_title("[SubsPlease] Frieren - 01 (1080p).mkv"),
            "Frieren - 01 (1080p)"
        );
        assert_eq!(
            clean_title("Dune.Part.Two.2024.2160p.mkv"),
            "Dune Part Two 2024 2160p"
        );
    }

    #[test]
    fn fast_hash_is_deterministic_and_scans_folder() {
        let dir = std::env::temp_dir().join(format!("muxy_scan_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Sample.Video.mp4");
        std::fs::write(&file, b"muxy-test-video-bytes-12345").unwrap();
        std::fs::write(dir.join("ignore.txt"), b"not a video").unwrap();

        let h1 = compute_fast_hash(&file, 27).unwrap();
        let h2 = compute_fast_hash(&file, 27).unwrap();
        assert_eq!(h1, h2);

        let folder = SharedFolder {
            id: "f1".into(),
            label: "Test".into(),
            path: dir.to_string_lossy().to_string(),
            category: FolderCategory::Movies,
            item_count: 0,
        };
        let (items, removed, skipped, errors) = scan_folder(&folder, &Default::default());
        assert_eq!(items.len(), 1);
        assert!(removed.is_empty());
        assert_eq!(skipped, 0);
        assert!(errors.is_empty());
        assert_eq!(items[0].title, "Sample Video");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
