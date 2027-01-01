use crate::models::FolderCategory;
use std::path::Path;

/// Structured filename metadata parsed from movies, series, anime, or personal videos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedMediaName {
    pub title: String,
    pub year: Option<i32>,
    pub season: Option<i32>,
    pub episode: Option<i32>,
    pub release_group: Option<String>,
    pub resolution: Option<String>,
}

const NOISE_TOKENS: &[&str] = &[
    "bluray", "bdrip", "brrip", "webrip", "web-dl", "webdl", "web", "hdtv", "dvdrip", "remux",
    "remastered", "extended", "unrated", "directors", "cut", "hdr", "hdr10", "hdr10+", "dv",
    "dolby", "vision", "atmos", "truehd", "dts", "dts-hd", "aac", "ac3", "eac3", "flac", "opus",
    "mp3", "x264", "x265", "h264", "h265", "hevc", "av1", "vp9", "10bit", "8bit", "dual-audio",
    "dual", "audio", "multi", "sub", "subs", "dub", "dubbed", "subbed", "eng", "jpn", "raw",
    "proper", "repack", "internal", "complete", "batch", "ova", "ona", "special", "ncop", "nced",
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

                // Preserve 4-digit year inside parens like "Inception (2010)"
                if ch == '(' && is_year(inner_trim).is_some() {
                    out.push(' ');
                    out.push_str(inner_trim);
                    out.push(' ');
                } else if is_resolution(inner_trim) && resolution.is_none() {
                    resolution = Some(inner_trim.to_lowercase());
                } else if ch == '[' && release_group.is_none() && out.trim().is_empty() && !inner_trim.is_empty() {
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

    // Pattern: S02E12 / S2E03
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

    // Pattern: 1x03 / 02x12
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

/// Parses anime episode numbers like `01`, `02v2`, `12` when preceded by `-`.
fn parse_episode_number(token: &str) -> Option<i32> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return None;
    }
    let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || digits.len() > 4 {
        return None;
    }
    let rest = &trimmed[digits.len()..];
    if rest.is_empty()
        || (rest.starts_with('v') && rest[1..].chars().all(|c| c.is_ascii_digit()) && rest.len() <= 3)
    {
        digits.parse::<i32>().ok().filter(|&n| n >= 0 && n <= 2000)
    } else {
        None
    }
}

/// Parse a video filename (and optional category hint) into clean metadata search fields.
pub fn parse_media_filename(file_name: &str, category: FolderCategory) -> ParsedMediaName {
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);

    // Personal phone/camera videos: keep clean readable name, do not strip date numbers as years
    if category == FolderCategory::Personal {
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
            release_group: None,
            resolution: None,
        };
    }

    let (without_brackets, release_group, bracket_resolution) = strip_bracket_groups(stem);
    let normalized = without_brackets.replace(['.', '_'], " ");
    let raw_tokens: Vec<&str> = normalized.split_whitespace().collect();

    let mut title_tokens: Vec<String> = Vec::new();
    let mut year: Option<i32> = None;
    let mut season: Option<i32> = None;
    let mut episode: Option<i32> = None;
    let mut resolution: Option<String> = bracket_resolution;
    let mut stop_collecting = false;

    let mut i = 0;
    while i < raw_tokens.len() {
        let tok = raw_tokens[i];
        let lower = tok.to_lowercase();

        if is_resolution(tok) {
            resolution = Some(lower);
            stop_collecting = true;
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

        // Anime separator ` - 01` or ` - 02v2`
        if tok == "-" && i + 1 < raw_tokens.len() {
            if let Some(ep) = parse_episode_number(raw_tokens[i + 1]) {
                if is_year(raw_tokens[i + 1]).is_none() && !title_tokens.is_empty() {
                    if episode.is_none() {
                        episode = Some(ep);
                    }
                    stop_collecting = true;
                    i += 2;
                    continue;
                }
            }
        }

        // `EP 05` / `E05` standalone
        if (lower == "ep" || lower == "e" || lower == "episode") && i + 1 < raw_tokens.len() {
            if let Some(ep) = parse_episode_number(raw_tokens[i + 1]) {
                if !title_tokens.is_empty() {
                    episode = Some(ep);
                    stop_collecting = true;
                    i += 2;
                    continue;
                }
            }
        }

        // Handle "S02" followed by "E12"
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

        // Release-group suffix like "x265-YURASUKA"
        if lower.starts_with("x265")
            || lower.starts_with("x264")
            || lower.starts_with("h265")
            || lower.starts_with("h264")
            || NOISE_TOKENS.contains(&lower.as_str())
        {
            stop_collecting = true;
            i += 1;
            continue;
        }

        // Year token (keep leading numeric titles like "2001 A Space Odyssey")
        if let Some(y) = is_year(tok) {
            if !title_tokens.is_empty() && year.is_none() {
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

    ParsedMediaName {
        title: final_title,
        year,
        season,
        episode,
        release_group,
        resolution,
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
    fn keeps_personal_video_names_intact() {
        let p = parse_media_filename("VID_20250412_183045.mp4", FolderCategory::Personal);
        assert_eq!(p.title, "VID 20250412 183045");
        assert_eq!(p.year, None);
        assert_eq!(p.episode, None);
    }
}
