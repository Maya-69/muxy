use crate::models::FolderCategory;
use std::path::Path;

/// Structured filename metadata parsed from movies, series, anime, or personal videos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedMediaName {
    pub title: String,
    pub year: Option<i32>,
    pub season: Option<i32>,
    pub episode: Option<i32>,
    pub episode_title: Option<String>,
    pub release_group: Option<String>,
    pub resolution: Option<String>,
    pub is_personal_clip: bool,
}

const NOISE_TOKENS: &[&str] = &[
    "bluray", "bdrip", "brrip", "webrip", "web-dl", "webdl", "web", "hdtv", "dvdrip", "remux",
    "remastered", "extended", "unrated", "directors", "cut", "hdr", "hdr10", "hdr10+", "dv",
    "dolby", "vision", "atmos", "truehd", "dts", "dts-hd", "aac", "aac2", "ac3", "eac3", "flac",
    "opus", "ddp", "ddp5", "dd5", "dd", "mp3", "x264", "x265", "h264", "h265", "hevc", "av1",
    "vp9", "10bit", "8bit", "dual-audio", "dual", "multi-audio", "audio", "multi", "sub", "subs",
    "dub", "dubbed", "subbed", "eng", "jpn", "raw", "proper", "repack", "internal", "complete",
    "batch", "ova", "ona", "special", "ncop", "nced", "bd-box", "bdbox", "uncensored", "retail",
    "amzn", "nf", "dsnp", "cr", "hidive",
];

fn is_resolution(token: &str) -> bool {
    matches!(
        token.to_lowercase().as_str(),
        "480p" | "540p" | "576p" | "720p" | "1080p" | "1080i" | "1440p" | "2160p" | "4k" | "8k"
    )
}

fn is_year(token: &str) -> Option<i32> {
    if token.len() == 4 && token.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(y) = token.parse::<i32>() {
            if (1900..=2035).contains(&y) {
                return Some(y);
            }
        }
    }
    None
}

/// Detects personal phone/camera clips or desktop screen recordings by filename pattern.
/// e.g. `2026 11 07-22 17.mp4`, `2026-12-06_17-54.mkv`, `VID_20250412_183045.mp4`, `Screen Recording ...`.
pub fn is_personal_recording(file_name: &str) -> bool {
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name)
        .trim();
    let lower = stem.to_lowercase();

    for prefix in [
        "vid_", "vid-", "img_", "img-", "mov_", "pxl_", "dsc_", "dji_", "screen recording",
        "screen_recording", "screenrecord", "recording ", "recording_", "desktop ", "replay ",
        "capture ", "whatsapp video", "snapchat",
    ] {
        if lower.starts_with(prefix) {
            return true;
        }
    }

    // Timestamp-led names like "2026 11 07-22 17" or "2026-11-07 22-17-03"
    let chars: Vec<char> = stem.chars().collect();
    if chars.len() >= 10
        && chars[0..4].iter().all(|c| c.is_ascii_digit())
        && matches!(chars[4], ' ' | '-' | '_')
        && chars[5..7].iter().all(|c| c.is_ascii_digit())
        && matches!(chars[7], ' ' | '-' | '_')
        && chars[8..10].iter().all(|c| c.is_ascii_digit())
    {
        return true;
    }

    false
}

/// Normalizes a show/movie title into a stable grouping key (ignores punctuation/case/season suffix).
pub fn normalize_series_key(title: &str) -> String {
    let lower = title.to_lowercase();
    let stripped = lower
        .replace(['.', '_', '-', ':', '!', '?', '\'', '"', ',', '(', ')', '[', ']'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    stripped
}

fn strip_bracket_groups(input: &str) -> (String, Option<String>, Option<String>) {
    let mut release_group = None;
    let mut resolution = None;
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if ch == '[' || ch == '(' {
            let close = if ch == '[' { ']' } else { ')' };
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == close) {
                let end = i + 1 + rel_end;
                let inner: String = chars[i + 1..end].iter().collect();
                let inner_trim = inner.trim();

                if ch == '(' && is_year(inner_trim).is_some() {
                    out.push(' ');
                    out.push_str(inner_trim);
                    out.push(' ');
                } else if is_resolution(inner_trim) && resolution.is_none() {
                    resolution = Some(inner_trim.to_lowercase());
                } else if ch == '['
                    && release_group.is_none()
                    && out.trim().is_empty()
                    && !inner_trim.is_empty()
                {
                    release_group = Some(inner_trim.to_string());
                }
                i = end + 1;
                continue;
            }
        }
        out.push(ch);
        i += 1;
    }

    (out, release_group, resolution)
}

/// Parses `S02E12`, `s1e4`, `2x05` patterns anywhere in a token.
fn parse_season_episode(token: &str) -> Option<(i32, i32)> {
    let lower = token.to_lowercase();
    let bytes = lower.as_bytes();

    if bytes.len() >= 4 && bytes[0] == b's' {
        if let Some(e_pos) = lower[1..].find('e') {
            let s_str = &lower[1..1 + e_pos];
            let rest = &lower[2 + e_pos..];
            let e_digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !s_str.is_empty()
                && s_str.chars().all(|c| c.is_ascii_digit())
                && !e_digits.is_empty()
            {
                if let (Ok(s), Ok(e)) = (s_str.parse::<i32>(), e_digits.parse::<i32>()) {
                    if (0..=99).contains(&s) && (0..=9999).contains(&e) {
                        return Some((s, e));
                    }
                }
            }
        }
    }

    if let Some(x_pos) = lower.find('x') {
        let s_str = &lower[..x_pos];
        let e_str = &lower[x_pos + 1..];
        let e_digits: String = e_str.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !s_str.is_empty()
            && s_str.chars().all(|c| c.is_ascii_digit())
            && !e_digits.is_empty()
            && s_str.len() <= 2
            && e_digits.len() <= 3
        {
            if let (Ok(s), Ok(e)) = (s_str.parse::<i32>(), e_digits.parse::<i32>()) {
                return Some((s, e));
            }
        }
    }

    None
}

/// Parses anime episode numbers like `01`, `02v2`, `12` when preceded by `-` or `Episode`.
fn parse_episode_number(token: &str) -> Option<i32> {
    let trimmed = token.trim().trim_start_matches(['e', 'E', 'p', 'P', '.']);
    let src = if trimmed.is_empty() { token.trim() } else { trimmed };
    let digits: String = src.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || digits.len() > 4 {
        return None;
    }
    let rest = &src[digits.len()..];
    if rest.is_empty()
        || (rest.starts_with('v')
            && rest[1..].chars().all(|c| c.is_ascii_digit())
            && rest.len() <= 3)
    {
        digits.parse::<i32>().ok().filter(|&n| (0..=2000).contains(&n))
    } else {
        None
    }
}

fn parse_ordinal_season(token: &str) -> Option<i32> {
    let lower = token.to_lowercase();
    for suffix in ["st", "nd", "rd", "th"] {
        if let Some(num) = lower.strip_suffix(suffix) {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                return num.parse::<i32>().ok().filter(|&n| (1..=50).contains(&n));
            }
        }
    }
    None
}

fn is_noise_token(tok: &str) -> bool {
    let lower = tok.to_lowercase();
    lower.starts_with("x265")
        || lower.starts_with("x264")
        || lower.starts_with("h265")
        || lower.starts_with("h264")
        || lower.starts_with("dual-audio")
        || lower.starts_with("multi-audio")
        || lower.starts_with("web-dl")
        || lower.starts_with("ddp5")
        || lower.starts_with("aac2")
        || lower.starts_with("opus")
        || lower == "5"
        || lower == "1"
        || lower == "2"
        || lower == "0"
        || lower == "7"
        || NOISE_TOKENS.contains(&lower.as_str())
}

/// Infers the most accurate library category given filename signals + metadata source.
pub fn infer_category(
    parsed: &ParsedMediaName,
    folder_category: FolderCategory,
    match_source: Option<&str>,
    is_jp_animation: bool,
) -> FolderCategory {
    if parsed.is_personal_clip || folder_category == FolderCategory::Personal {
        return FolderCategory::Personal;
    }
    if match_source == Some("anilist") || is_jp_animation {
        return FolderCategory::Anime;
    }
    if folder_category == FolderCategory::Anime {
        return FolderCategory::Anime;
    }
    if parsed.season.is_some() || parsed.episode.is_some() {
        return FolderCategory::Series;
    }
    folder_category
}

/// Parse a video filename (and optional category hint) into clean metadata search fields.
pub fn parse_media_filename(file_name: &str, category: FolderCategory) -> ParsedMediaName {
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);

    let personal = category == FolderCategory::Personal || is_personal_recording(file_name);
    if personal {
        let cleaned = stem
            .replace(['.', '_'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        return ParsedMediaName {
            title: if cleaned.is_empty() {
                stem.to_string()
            } else {
                cleaned
            },
            year: None,
            season: None,
            episode: None,
            episode_title: None,
            release_group: None,
            resolution: None,
            is_personal_clip: true,
        };
    }

    let (without_brackets, release_group, bracket_resolution) = strip_bracket_groups(stem);
    // Normalize dashes surrounded by spaces or dots/underscores while preserving hyphenated words
    let normalized = without_brackets
        .replace(" - ", " - ")
        .replace(['.', '_'], " ");
    let raw_tokens: Vec<&str> = normalized.split_whitespace().collect();

    let mut title_tokens: Vec<String> = Vec::new();
    let mut ep_title_tokens: Vec<String> = Vec::new();
    let mut year: Option<i32> = None;
    let mut season: Option<i32> = None;
    let mut episode: Option<i32> = None;
    let mut resolution: Option<String> = bracket_resolution;
    let mut stop_collecting = false;
    let mut collect_ep_title = false;

    let mut i = 0;
    while i < raw_tokens.len() {
        let tok = raw_tokens[i];
        let lower = tok.to_lowercase();

        if is_resolution(tok) {
            resolution = Some(lower);
            stop_collecting = true;
            collect_ep_title = false;
            i += 1;
            continue;
        }

        if let Some((s, e)) = parse_season_episode(tok) {
            if season.is_none() {
                season = Some(s);
            }
            if episode.is_none() {
                episode = Some(e);
            }
            stop_collecting = true;
            i += 1;
            continue;
        }

        // "Season 2" / "Season 03"
        if lower == "season" && i + 1 < raw_tokens.len() && !title_tokens.is_empty() {
            if let Ok(s) = raw_tokens[i + 1].parse::<i32>() {
                if (1..=50).contains(&s) {
                    season = Some(s);
                    stop_collecting = true;
                    i += 2;
                    continue;
                }
            }
        }

        // "2nd Season" / "3rd Season"
        if i + 1 < raw_tokens.len() && raw_tokens[i + 1].eq_ignore_ascii_case("season") && !title_tokens.is_empty() {
            if let Some(s) = parse_ordinal_season(tok) {
                season = Some(s);
                stop_collecting = true;
                i += 2;
                continue;
            }
        }

        // Anime separator ` - 01` or ` - 02v2`
        if tok == "-" && i + 1 < raw_tokens.len() && !title_tokens.is_empty() {
            if let Some(ep) = parse_episode_number(raw_tokens[i + 1]) {
                if is_year(raw_tokens[i + 1]).is_none() && raw_tokens[i + 1].chars().all(|c| c.is_ascii_digit() || c == 'v') {
                    if episode.is_none() {
                        episode = Some(ep);
                        collect_ep_title = true;
                    }
                    stop_collecting = true;
                    i += 2;
                    continue;
                }
            }
        }

        // `EP 05` / `E05` / `Episode 02`
        if (lower == "ep" || lower == "e" || lower == "episode") && i + 1 < raw_tokens.len() && !title_tokens.is_empty() {
            if let Some(ep) = parse_episode_number(raw_tokens[i + 1]) {
                episode = Some(ep);
                stop_collecting = true;
                collect_ep_title = true;
                i += 2;
                continue;
            }
        }

        // Handle standalone "S02" / "S2"
        if lower.starts_with('s')
            && lower.len() <= 3
            && lower[1..].chars().all(|c| c.is_ascii_digit())
            && !lower[1..].is_empty()
            && !title_tokens.is_empty()
        {
            if let Ok(s) = lower[1..].parse::<i32>() {
                season = Some(s);
                stop_collecting = true;
                i += 1;
                continue;
            }
        }

        // Handle release noise (stop collecting title AND ep title)
        if lower.starts_with("x265")
            || lower.starts_with("x264")
            || lower.starts_with("h265")
            || lower.starts_with("h264")
            || NOISE_TOKENS.contains(&lower.as_str())
        {
            stop_collecting = true;
            collect_ep_title = false;
            i += 1;
            continue;
        }

        // Stop collecting episode title if trailing audio channel digits like "Opus 5 1" appear
        if stop_collecting && is_noise_token(tok) {
            collect_ep_title = false;
            i += 1;
            continue;
        }

        // Year token (keep leading numeric titles like "2001 A Space Odyssey")
        if let Some(y) = is_year(tok) {
            if !title_tokens.is_empty() && year.is_none() && !collect_ep_title {
                year = Some(y);
                stop_collecting = true;
                i += 1;
                continue;
            }
        }

        if !stop_collecting {
            if tok != "-" {
                title_tokens.push(tok.to_string());
            }
        } else if collect_ep_title && tok != "-" {
            ep_title_tokens.push(tok.to_string());
        }
        i += 1;
    }

    let title = title_tokens.join(" ").trim().to_string();
    let final_title = if title.is_empty() {
        stem.replace(['.', '_'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        title
    };

    let ep_title = ep_title_tokens
        .join(" ")
        .trim_matches([' ', '-', ':'])
        .to_string();

    ParsedMediaName {
        title: final_title,
        year,
        season,
        episode,
        episode_title: if ep_title.is_empty() { None } else { Some(ep_title) },
        release_group,
        resolution,
        is_personal_clip: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_anime_release_names() {
        let p = parse_media_filename(
            "[SubsPlease] Frieren - 01 (1080p) [ABC123DE].mkv",
            FolderCategory::Anime,
        );
        assert_eq!(p.title, "Frieren");
        assert_eq!(p.episode, Some(1));
        assert_eq!(p.release_group.as_deref(), Some("SubsPlease"));
        assert_eq!(p.resolution.as_deref(), Some("1080p"));

        let v2 = parse_media_filename(
            "[Erai-raws] Dandadan - 02v2 [1080p][HEVC].mkv",
            FolderCategory::Anime,
        );
        assert_eq!(v2.title, "Dandadan");
        assert_eq!(v2.episode, Some(2));
        assert_eq!(v2.resolution.as_deref(), Some("1080p"));

        let sxf = parse_media_filename(
            "SPY x FAMILY S02E12 1080p BluRay Dual-Audio Opus 5 1 x265-YURASUKA.mkv",
            FolderCategory::Anime,
        );
        assert_eq!(sxf.title, "SPY x FAMILY");
        assert_eq!(sxf.season, Some(2));
        assert_eq!(sxf.episode, Some(12));
        assert_eq!(sxf.resolution.as_deref(), Some("1080p"));

        let azu = parse_media_filename(
            "Azumanga Daioh - Episode 02 - Osaka Day.mkv",
            FolderCategory::Movies,
        );
        assert_eq!(azu.title, "Azumanga Daioh");
        assert_eq!(azu.episode, Some(2));
        assert_eq!(azu.episode_title.as_deref(), Some("Osaka Day"));
        assert!(!azu.is_personal_clip);

        let sxf3 = parse_media_filename(
            "SPY.x.FAMILY.S03.1080p.BluRay.Dual-Audio.Opus.2.0.x265-YURASUKA.mkv",
            FolderCategory::Movies,
        );
        assert_eq!(sxf3.title, "SPY x FAMILY");
        assert_eq!(sxf3.season, Some(3));
        assert_eq!(infer_category(&sxf3, FolderCategory::Movies, None, false), FolderCategory::Series);
        assert_eq!(infer_category(&sxf3, FolderCategory::Movies, Some("anilist"), false), FolderCategory::Anime);
    }

    #[test]
    fn parses_movies_and_series() {
        let dune = parse_media_filename(
            "Dune.Part.Two.2024.2160p.WEB-DL.HDR.x265.mkv",
            FolderCategory::Movies,
        );
        assert_eq!(dune.title, "Dune Part Two");
        assert_eq!(dune.year, Some(2024));
        assert_eq!(dune.resolution.as_deref(), Some("2160p"));

        let inc = parse_media_filename("Inception (2010) [1080p].mp4", FolderCategory::Movies);
        assert_eq!(inc.title, "Inception");
        assert_eq!(inc.year, Some(2010));

        let bb = parse_media_filename(
            "Breaking.Bad.S05E14.1080p.BluRay.x264.mkv",
            FolderCategory::Series,
        );
        assert_eq!(bb.title, "Breaking Bad");
        assert_eq!(bb.season, Some(5));
        assert_eq!(bb.episode, Some(14));

        let alt = parse_media_filename("Avatar - 1x03 - The Southern Air Temple.mp4", FolderCategory::Series);
        assert_eq!(alt.title, "Avatar");
        assert_eq!(alt.season, Some(1));
        assert_eq!(alt.episode, Some(3));
    }

    #[test]
    fn keeps_personal_video_names_and_detects_screen_recordings() {
        let p = parse_media_filename("VID_20250412_183045.mp4", FolderCategory::Movies);
        assert!(p.is_personal_clip);
        assert_eq!(infer_category(&p, FolderCategory::Movies, None, false), FolderCategory::Personal);

        let rec = parse_media_filename("2026 11 07-22 17.mp4", FolderCategory::Movies);
        assert!(rec.is_personal_clip);
        assert_eq!(infer_category(&rec, FolderCategory::Movies, None, false), FolderCategory::Personal);
    }
}
