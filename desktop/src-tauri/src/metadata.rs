use crate::db::Database;
use crate::media::safe_resolve_path;
use crate::models::{
    now_ms, EnrichReport, FolderCategory, MediaMetadata, MetadataCandidate,
};
use crate::parser::parse_media_filename;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const ANILIST_GRAPHQL_URL: &str = "https://graphql.anilist.co";
const TMDB_API_BASE: &str = "https://api.themoviedb.org/3";
const TMDB_IMG_POSTER: &str = "https://image.tmdb.org/t/p/w500";
const TMDB_IMG_BACKDROP: &str = "https://image.tmdb.org/t/p/w1280";

const ANILIST_QUERY: &str = r#"
query ($search: String) {
  Page(page: 1, perPage: 6) {
    media(search: $search, type: ANIME, sort: SEARCH_MATCH) {
      id
      title {
        english
        romaji
        native
      }
      description(asHtml: false)
      seasonYear
      averageScore
      genres
      coverImage {
        extraLarge
        large
      }
      bannerImage
    }
  }
}
"#;

pub fn artwork_dir(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("artwork")
}

/// Resolves the user's local-only TMDB API key (SQLite settings -> env var -> dev .env.local).
/// Never logs or commits the key.
pub fn resolve_tmdb_api_key(db: &Database) -> Option<String> {
    if let Some(k) = db.get_meta("tmdb_api_key") {
        let trimmed = k.trim();
        if !trimmed.is_empty() && trimmed != "your_tmdb_api_key_here" {
            return Some(trimmed.to_string());
        }
    }
    if let Ok(k) = std::env::var("TMDB_API_KEY") {
        let trimmed = k.trim();
        if !trimmed.is_empty() && trimmed != "your_tmdb_api_key_here" {
            return Some(trimmed.to_string());
        }
    }
    // Dev convenience: check local gitignored .env.local without ever bundling it
    for candidate in [".env.local", "../.env.local", "../../.env.local"] {
        if let Ok(content) = std::fs::read_to_string(candidate) {
            for line in content.lines() {
                let line = line.trim();
                if let Some(val) = line.strip_prefix("TMDB_API_KEY=") {
                    let v = val.trim().trim_matches('"').trim_matches('\'');
                    if !v.is_empty() && v != "your_tmdb_api_key_here" {
                        return Some(v.to_string());
                    }
                }
            }
        }
    }
    None
}

fn meta_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent("Muxy/0.1 (https://github.com/Maya-69/muxy)")
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

pub fn tmdb_genre_name(id: i64) -> Option<&'static str> {
    match id {
        28 => Some("Action"),
        12 => Some("Adventure"),
        16 => Some("Animation"),
        35 => Some("Comedy"),
        80 => Some("Crime"),
        99 => Some("Documentary"),
        18 => Some("Drama"),
        10751 => Some("Family"),
        14 => Some("Fantasy"),
        36 => Some("History"),
        27 => Some("Horror"),
        10402 => Some("Music"),
        9648 => Some("Mystery"),
        10749 => Some("Romance"),
        878 => Some("Sci-Fi"),
        10770 => Some("TV Movie"),
        53 => Some("Thriller"),
        10752 => Some("War"),
        37 => Some("Western"),
        10759 => Some("Action & Adventure"),
        10762 => Some("Kids"),
        10763 => Some("News"),
        10764 => Some("Reality"),
        10765 => Some("Sci-Fi & Fantasy"),
        10766 => Some("Soap"),
        10767 => Some("Talk"),
        10768 => Some("War & Politics"),
        _ => None,
    }
}

pub fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&#039;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn parse_anilist_response(json: &Value) -> Vec<MetadataCandidate> {
    let Some(list) = json
        .pointer("/data/Page/media")
        .and_then(|v| v.as_array())
    else {
        return Vec::new();
    };

    list.iter()
        .filter_map(|m| {
            let id = m.get("id").and_then(|v| v.as_i64())?;
            let title = m
                .pointer("/title/english")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .or_else(|| m.pointer("/title/romaji").and_then(|v| v.as_str()))
                .or_else(|| m.pointer("/title/native").and_then(|v| v.as_str()))?
                .to_string();
            let year = m
                .get("seasonYear")
                .and_then(|v| v.as_i64())
                .map(|y| y as i32);
            let rating = m
                .get("averageScore")
                .and_then(|v| v.as_f64())
                .map(|s| ((s / 10.0) * 10.0).round() / 10.0);
            let overview = m
                .get("description")
                .and_then(|v| v.as_str())
                .map(strip_html_tags)
                .filter(|s| !s.is_empty());
            let genres = m
                .get("genres")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|g| g.as_str().map(str::to_string))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let poster_url = m
                .pointer("/coverImage/extraLarge")
                .and_then(|v| v.as_str())
                .or_else(|| m.pointer("/coverImage/large").and_then(|v| v.as_str()))
                .map(str::to_string);
            let backdrop_url = m
                .get("bannerImage")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .or_else(|| poster_url.clone());

            Some(MetadataCandidate {
                source: "anilist".into(),
                external_id: id,
                title,
                year,
                rating,
                overview,
                genres,
                poster_url,
                backdrop_url,
            })
        })
        .collect()
}

pub fn parse_tmdb_response(json: &Value, is_tv: bool) -> Vec<MetadataCandidate> {
    let Some(results) = json.get("results").and_then(|v| v.as_array()) else {
        return Vec::new();
    };

    results
        .iter()
        .take(6)
        .filter_map(|r| {
            let id = r.get("id").and_then(|v| v.as_i64())?;
            let title = if is_tv {
                r.get("name").or_else(|| r.get("original_name"))
            } else {
                r.get("title").or_else(|| r.get("original_title"))
            }
            .and_then(|v| v.as_str())?
            .to_string();
            let date_field = if is_tv { "first_air_date" } else { "release_date" };
            let year = r
                .get(date_field)
                .and_then(|v| v.as_str())
                .and_then(|d| d.get(0..4))
                .and_then(|y| y.parse::<i32>().ok());
            let rating = r
                .get("vote_average")
                .and_then(|v| v.as_f64())
                .filter(|&v| v > 0.0)
                .map(|v| (v * 10.0).round() / 10.0);
            let overview = r
                .get("overview")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let genres = r
                .get("genre_ids")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|g| g.as_i64().and_then(tmdb_genre_name))
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let poster_url = r
                .get("poster_path")
                .and_then(|v| v.as_str())
                .map(|p| format!("{TMDB_IMG_POSTER}{p}"));
            let backdrop_url = r
                .get("backdrop_path")
                .and_then(|v| v.as_str())
                .map(|p| format!("{TMDB_IMG_BACKDROP}{p}"));

            Some(MetadataCandidate {
                source: "tmdb".into(),
                external_id: id,
                title,
                year,
                rating,
                overview,
                genres,
                poster_url,
                backdrop_url,
            })
        })
        .collect()
}

pub fn artwork_cache_filename(url: &str, kind: &str) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(url.as_bytes());
    let key = &hasher.finalize().to_hex()[..20];
    let ext = if url.to_lowercase().contains(".png") {
        "png"
    } else if url.to_lowercase().contains(".webp") {
        "webp"
    } else {
        "jpg"
    };
    format!("{key}_{kind}.{ext}")
}

pub fn detect_image_mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "image/jpeg"
    }
}

pub async fn download_and_cache_image(
    client: &reqwest::Client,
    cache_root: &Path,
    url: &str,
    kind: &str,
) -> Option<String> {
    if url.trim().is_empty() {
        return None;
    }
    let _ = std::fs::create_dir_all(cache_root);
    let fname = artwork_cache_filename(url, kind);
    let dest = cache_root.join(&fname);
    if dest.is_file() && dest.metadata().map(|m| m.len() > 256).unwrap_or(false) {
        return Some(fname);
    }
    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    if bytes.len() < 256 {
        return None;
    }
    let tmp = cache_root.join(format!("{fname}.tmp"));
    std::fs::write(&tmp, &bytes).ok()?;
    let _ = std::fs::rename(&tmp, &dest);
    Some(fname)
}

pub fn find_ffmpeg() -> Option<PathBuf> {
    let probe_name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let mut cmd = Command::new(probe_name);
    cmd.arg("-version");
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    if cmd.output().map(|o| o.status.success()).unwrap_or(false) {
        return Some(PathBuf::from(probe_name));
    }

    #[cfg(windows)]
    {
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            let winget_dir = PathBuf::from(local_app)
                .join("Microsoft")
                .join("WinGet")
                .join("Packages");
            if let Ok(entries) = std::fs::read_dir(winget_dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_lowercase();
                    if name.contains("ffmpeg") {
                        for sub in walkdir::WalkDir::new(entry.path()).max_depth(4).into_iter().flatten() {
                            if sub.file_type().is_file()
                                && sub.file_name().to_string_lossy().eq_ignore_ascii_case("ffmpeg.exe")
                            {
                                return Some(sub.into_path());
                            }
                        }
                    }
                }
            }
        }
        for p in [
            r"C:\ffmpeg\bin\ffmpeg.exe",
            r"C:\Program Files\ffmpeg\bin\ffmpeg.exe",
        ] {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Some(pb);
            }
        }
    }

    #[cfg(not(windows))]
    {
        for p in ["/usr/bin/ffmpeg", "/usr/local/bin/ffmpeg", "/opt/homebrew/bin/ffmpeg"] {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Some(pb);
            }
        }
    }

    None
}

/// Finds `ffprobe` next to `ffmpeg` or on `PATH`.
pub fn find_ffprobe() -> Option<PathBuf> {
    if let Some(ffmpeg) = find_ffmpeg() {
        let probe_name = if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" };
        if let Some(parent) = ffmpeg.parent() {
            let sibling = parent.join(probe_name);
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }
    let probe_name = if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" };
    let mut cmd = Command::new(probe_name);
    cmd.arg("-version");
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    if cmd.output().map(|o| o.status.success()).unwrap_or(false) {
        return Some(PathBuf::from(probe_name));
    }
    None
}

fn probe_representative_seek_sec(source: &str) -> Option<u64> {
    let ffprobe = find_ffprobe()?;
    let mut cmd = Command::new(ffprobe);
    cmd.args([
        "-v", "error", "-show_entries", "format=duration", "-of", "default=noprint_wrappers=1:nokey=1", source,
    ]);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let secs = String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().ok()?;
    if secs.is_finite() && secs > 10.0 {
        Some((secs * 0.12).clamp(3.0, 120.0) as u64)
    } else {
        None
    }
}

/// Extracts a sharp, non-black representative JPEG frame via `ffmpeg` (`thumbnail=n=30` filter).
/// Works for both local file paths AND remote HTTP 206 Range stream URLs without full download.
pub fn generate_video_thumbnail_from_source(source: &str, cache_root: &Path, item_id: &str) -> Option<String> {
    let ffmpeg = find_ffmpeg()?;
    let _ = std::fs::create_dir_all(cache_root);
    let fname = format!("{item_id}_thumb.jpg");
    let dest = cache_root.join(&fname);
    if dest.is_file() && dest.metadata().map(|m| m.len() > 256).unwrap_or(false) {
        return Some(fname);
    }

    let mut seeks = Vec::new();
    if let Some(s) = probe_representative_seek_sec(source) {
        seeks.push(s.to_string());
    }
    seeks.push("15".to_string());
    seeks.push("3".to_string());
    seeks.push("0".to_string());

    for seek_sec in seeks {
        let mut cmd = Command::new(&ffmpeg);
        cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-ss", &seek_sec, "-i", source]);
        cmd.args(["-frames:v", "1", "-vf", "thumbnail=n=24,scale=640:-1", "-q:v", "3"]);
        cmd.arg(&dest);
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000);
        if cmd.output().map(|o| o.status.success()).unwrap_or(false)
            && dest.is_file()
            && dest.metadata().map(|m| m.len() > 256).unwrap_or(false)
        {
            return Some(fname);
        }
    }
    None
}

/// Extracts a single JPEG frame for Personal videos or unmatched files via `ffmpeg`.
#[allow(dead_code)]
pub fn generate_video_thumbnail(video_path: &Path, cache_root: &Path, item_id: &str) -> Option<String> {
    generate_video_thumbnail_from_source(&video_path.to_string_lossy(), cache_root, item_id)
}

pub async fn search_anilist(query: &str) -> Result<Vec<MetadataCandidate>, String> {
    let client = meta_client();
    let body = serde_json::json!({
        "query": ANILIST_QUERY,
        "variables": { "search": query.trim() }
    });
    let resp = client
        .post(ANILIST_GRAPHQL_URL)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("AniList lookup failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("AniList returned HTTP {}", resp.status()));
    }
    let json: Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid AniList JSON: {e}"))?;
    Ok(parse_anilist_response(&json))
}

pub async fn search_tmdb(
    api_key: &str,
    query: &str,
    is_tv: bool,
    year: Option<i32>,
) -> Result<Vec<MetadataCandidate>, String> {
    let client = meta_client();
    let endpoint = if is_tv { "tv" } else { "movie" };
    let mut req = client
        .get(format!("{TMDB_API_BASE}/search/{endpoint}"))
        .query(&[("api_key", api_key), ("query", query.trim())]);
    let year_str = year.map(|y| y.to_string());
    if let Some(ref y) = year_str {
        req = req.query(&[(if is_tv { "first_air_date_year" } else { "year" }, y.as_str())]);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("TMDB lookup failed: {e}"))?;
    if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err("TMDB API key is invalid. Check your key in Settings.".into());
    }
    if !resp.status().is_success() {
        return Err(format!("TMDB returned HTTP {}", resp.status()));
    }
    let json: Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid TMDB JSON: {e}"))?;
    Ok(parse_tmdb_response(&json, is_tv))
}

pub async fn search_candidates(
    db: &Database,
    query: &str,
    category: FolderCategory,
    year: Option<i32>,
) -> Result<Vec<MetadataCandidate>, String> {
    match category {
        FolderCategory::Anime => search_anilist(query).await,
        FolderCategory::Movies | FolderCategory::Series => {
            let Some(key) = resolve_tmdb_api_key(db) else {
                return Err(
                    "TMDB API key not configured. Add your free TMDB key in Settings (AniList anime works without a key).".into(),
                );
            };
            search_tmdb(&key, query, category == FolderCategory::Series, year).await
        }
        FolderCategory::Personal => Ok(Vec::new()),
    }
}

pub async fn apply_candidate(
    db: &Database,
    app_data_dir: &Path,
    item_id: &str,
    candidate: &MetadataCandidate,
    season: Option<i32>,
    episode: Option<i32>,
    locked: bool,
) -> Result<MediaMetadata, String> {
    let cache_root = artwork_dir(app_data_dir);
    let client = meta_client();

    let poster_file = if let Some(ref url) = candidate.poster_url {
        download_and_cache_image(&client, &cache_root, url, "poster").await
    } else {
        None
    };
    let backdrop_file = if let Some(ref url) = candidate.backdrop_url {
        download_and_cache_image(&client, &cache_root, url, "backdrop").await
    } else {
        None
    };

    let meta = MediaMetadata {
        item_id: item_id.to_string(),
        display_title: Some(candidate.title.clone()),
        tmdb_id: if candidate.source == "tmdb" {
            Some(candidate.external_id)
        } else {
            None
        },
        anilist_id: if candidate.source == "anilist" {
            Some(candidate.external_id)
        } else {
            None
        },
        year: candidate.year,
        season,
        episode,
        rating: candidate.rating,
        overview: candidate.overview.clone(),
        genres: candidate.genres.clone(),
        poster_file,
        backdrop_file,
        thumb_file: None,
        poster_url: None,
        backdrop_url: None,
        thumb_url: None,
        match_source: candidate.source.clone(),
        locked,
        updated_at_ms: now_ms(),
    };
    db.upsert_media_metadata(&meta).map_err(|e| e.to_string())?;
    Ok(meta)
}

/// Enriches ALL catalog items (local AND remote) lacking locked metadata:
/// 1. Anime -> AniList GraphQL (no key needed); fallback to TMDB if key exists
/// 2. Movies / Series -> TMDB REST v3 (shared key); fallback to AniList if key missing or 0 hits
/// 3. Personal / unmatched -> `ffmpeg` representative non-black frame (works over local path OR HTTP Range!)
pub async fn enrich_local_library(
    db: &Database,
    app_data_dir: &Path,
    port: u16,
    force: bool,
) -> EnrichReport {
    let identity = db.get_identity(port);
    let tmdb_key = resolve_tmdb_api_key(db);
    let ffmpeg_available = find_ffmpeg().is_some();
    let cache_root = artwork_dir(app_data_dir);
    let items = db
        .list_all_items_for_enrich(&identity.device_id)
        .unwrap_or_default();

    let mut report = EnrichReport {
        enriched: 0,
        thumbnails: 0,
        skipped: 0,
        tmdb_key_missing: tmdb_key.is_none(),
        ffmpeg_available,
        errors: Vec::new(),
    };

    // Deduplicate remote API lookups across episodes of the same series/season!
    let mut lookup_cache: std::collections::HashMap<String, Option<MetadataCandidate>> =
        std::collections::HashMap::new();

    for (item, folder_root, remote_stream_url) in items {
        let existing = db.get_media_metadata(&item.id).ok().flatten();
        if let Some(ref ex) = existing {
            if ex.locked {
                report.skipped += 1;
                continue;
            }
            let has_local_art = ex.poster_file.is_some() || ex.thumb_file.is_some();
            let has_remote_art = ex.poster_url.is_some() || ex.thumb_url.is_some();
            if !force && (has_local_art || has_remote_art) {
                report.skipped += 1;
                continue;
            }
        }

        let file_name = Path::new(&item.relative_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&item.title);
        let parsed = parse_media_filename(file_name, item.category);
        let local_path = folder_root
            .as_deref()
            .and_then(|root| safe_resolve_path(root, &item.relative_path));

        // Immediately classify personal clips / episodic items even before network lookup
        let initial_cat = crate::parser::infer_category(&parsed, item.category, None, false);
        if initial_cat != item.category {
            let _ = db.update_item_category(&item.id, initial_cat);
        }

        let norm_key = crate::parser::normalize_series_key(&parsed.title);
        let cache_key = format!(
            "{}::{}::{}",
            initial_cat.as_str(),
            norm_key,
            parsed.season.unwrap_or(0)
        );

        let mut matched_cand: Option<MetadataCandidate> = None;

        if initial_cat != FolderCategory::Personal {
            if let Some(cached) = lookup_cache.get(&cache_key) {
                matched_cand = cached.clone();
            } else {
                // Season-aware AniList search helper (tries "Title Season N" first when season >= 2)
                let anilist_query_order: Vec<String> = match parsed.season {
                    Some(s) if s >= 2 => vec![format!("{} Season {}", parsed.title, s), parsed.title.clone()],
                    _ => vec![parsed.title.clone()],
                };

                let is_episodic = parsed.season.is_some() || parsed.episode.is_some();
                match initial_cat {
                    FolderCategory::Anime => {
                        for q in &anilist_query_order {
                            match search_anilist(q).await {
                                Ok(cands) => {
                                    if let Some(best) = cands.first() {
                                        matched_cand = Some(best.clone());
                                        break;
                                    }
                                }
                                Err(e) => report.errors.push(format!("{q}: {e}")),
                            }
                        }
                        if matched_cand.is_none() {
                            if let Some(ref key) = tmdb_key {
                                if let Ok(cands) = search_tmdb(key, &parsed.title, true, parsed.year).await {
                                    matched_cand = cands.into_iter().next();
                                }
                            }
                        }
                    }
                    FolderCategory::Movies | FolderCategory::Series => {
                        let try_tv = initial_cat == FolderCategory::Series || is_episodic;
                        if let Some(ref key) = tmdb_key {
                            match search_tmdb(key, &parsed.title, try_tv, parsed.year).await {
                                Ok(cands) => {
                                    matched_cand = cands.into_iter().next();
                                }
                                Err(e) => report.errors.push(format!("{}: {e}", parsed.title)),
                            }
                        }
                        // Fallback to AniList (zero-key!) for anime placed inside Movies/Series folders
                        if matched_cand.is_none() {
                            for q in &anilist_query_order {
                                if let Ok(cands) = search_anilist(q).await {
                                    if let Some(best) = cands.first() {
                                        matched_cand = Some(best.clone());
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    FolderCategory::Personal => {}
                }
                lookup_cache.insert(cache_key, matched_cand.clone());
            }
        }

        let mut matched = false;
        if let Some(ref best) = matched_cand {
            let final_cat = crate::parser::infer_category(
                &parsed,
                initial_cat,
                Some(best.source.as_str()),
                false,
            );
            if final_cat != item.category {
                let _ = db.update_item_category(&item.id, final_cat);
            }
            if apply_candidate(db, app_data_dir, &item.id, best, parsed.season, parsed.episode, false)
                .await
                .is_ok()
            {
                report.enriched += 1;
                matched = true;
            }
        }

        // Fallback: extract representative non-black frame via ffmpeg (local path OR remote HTTP Range URL!)
        if !matched {
            let mut thumb_file = existing.as_ref().and_then(|e| e.thumb_file.clone());
            if thumb_file.is_none() || force {
                let source_opt = local_path
                    .filter(|p| p.is_file())
                    .map(|p| p.to_string_lossy().to_string())
                    .or(remote_stream_url);
                if let Some(src) = source_opt {
                    let cache_clone = cache_root.clone();
                    let id_clone = item.id.clone();
                    if let Ok(Some(fname)) = tokio::task::spawn_blocking(move || {
                        generate_video_thumbnail_from_source(&src, &cache_clone, &id_clone)
                    })
                    .await
                    {
                        thumb_file = Some(fname);
                        report.thumbnails += 1;
                    }
                }
            }
            let meta = MediaMetadata {
                item_id: item.id.clone(),
                display_title: Some(parsed.title),
                tmdb_id: None,
                anilist_id: None,
                year: parsed.year,
                season: parsed.season,
                episode: parsed.episode,
                rating: None,
                overview: None,
                genres: Vec::new(),
                poster_file: None,
                backdrop_file: None,
                thumb_file,
                poster_url: None,
                backdrop_url: None,
                thumb_url: None,
                match_source: if item.category == FolderCategory::Personal {
                    "local".into()
                } else {
                    "parsed".into()
                },
                locked: false,
                updated_at_ms: now_ms(),
            };
            let _ = db.upsert_media_metadata(&meta);
        }
    }

    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_anilist_graphql_and_strips_html() {
        let sample = serde_json::json!({
            "data": {
                "Page": {
                    "media": [{
                        "id": 154587,
                        "title": { "english": "Frieren: Beyond Journey's End", "romaji": "Sousou no Frieren" },
                        "description": "After a ten-year quest,<br><i>Frieren</i> begins a new journey &amp; learns.",
                        "seasonYear": 2023,
                        "averageScore": 91,
                        "genres": ["Adventure", "Drama", "Fantasy"],
                        "coverImage": { "extraLarge": "https://img.example/poster.jpg" },
                        "bannerImage": "https://img.example/banner.jpg"
                    }]
                }
            }
        });
        let cands = parse_anilist_response(&sample);
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0].external_id, 154587);
        assert_eq!(cands[0].source, "anilist");
        assert_eq!(cands[0].year, Some(2023));
        assert_eq!(cands[0].rating, Some(9.1));
        assert_eq!(cands[0].genres, vec!["Adventure", "Drama", "Fantasy"]);
        assert_eq!(
            cands[0].overview.as_deref(),
            Some("After a ten-year quest,Frieren begins a new journey & learns.")
        );
    }

    #[test]
    fn parses_tmdb_movie_and_tv_responses() {
        let movie = serde_json::json!({
            "results": [{
                "id": 693134,
                "title": "Dune: Part Two",
                "release_date": "2024-02-27",
                "vote_average": 8.26,
                "overview": "Paul Atreides unites with the Fremen.",
                "genre_ids": [878, 12],
                "poster_path": "/dune_poster.jpg",
                "backdrop_path": "/dune_bg.jpg"
            }]
        });
        let res = parse_tmdb_response(&movie, false);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].external_id, 693134);
        assert_eq!(res[0].year, Some(2024));
        assert_eq!(res[0].rating, Some(8.3));
        assert_eq!(res[0].genres, vec!["Sci-Fi", "Adventure"]);
        assert_eq!(res[0].poster_url.as_deref(), Some("https://image.tmdb.org/t/p/w500/dune_poster.jpg"));

        let tv = serde_json::json!({
            "results": [{
                "id": 1396,
                "name": "Breaking Bad",
                "first_air_date": "2008-01-20",
                "vote_average": 8.9,
                "genre_ids": [18, 80]
            }]
        });
        let tv_res = parse_tmdb_response(&tv, true);
        assert_eq!(tv_res[0].title, "Breaking Bad");
        assert_eq!(tv_res[0].year, Some(2008));
        assert_eq!(tv_res[0].genres, vec!["Drama", "Crime"]);
    }

    #[test]
    fn artwork_cache_keys_and_mime_detection() {
        let f1 = artwork_cache_filename("https://example.com/a.jpg", "poster");
        let f2 = artwork_cache_filename("https://example.com/a.jpg", "poster");
        let f3 = artwork_cache_filename("https://example.com/b.png", "backdrop");
        assert_eq!(f1, f2);
        assert!(f1.ends_with("_poster.jpg"));
        assert!(f3.ends_with("_backdrop.png"));

        assert_eq!(detect_image_mime(&[0x89, b'P', b'N', b'G', 0, 0]), "image/png");
        assert_eq!(detect_image_mime(b"RIFF\x00\x00\x00\x00WEBPxxxx"), "image/webp");
        assert_eq!(detect_image_mime(&[0xFF, 0xD8, 0xFF, 0xE0]), "image/jpeg");
    }
}
