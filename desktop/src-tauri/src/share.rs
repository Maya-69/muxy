use crate::models::{ShareLink, ShareProvider, ShareProviderInfo};
use crate::net::{detect_lan_ips, detect_tailscale_ip};
use rand::RngCore;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct ShareManager {
    zrok_child: Mutex<Option<(Child, String)>>,
    funnel_base_url: Mutex<Option<String>>,
}

impl ShareManager {
    pub fn new() -> Self {
        Self {
            zrok_child: Mutex::new(None),
            funnel_base_url: Mutex::new(None),
        }
    }

    pub fn detect_providers(&self, port: u16) -> Vec<ShareProviderInfo> {
        let mut providers = Vec::new();

        // 1. Tailscale Funnel (default public share provider)
        let ts_dns = detect_tailscale_dns_name();
        let funnel_running = self
            .funnel_base_url
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .or_else(detect_active_funnel_url);
        let ts_available = ts_dns.is_some();
        providers.push(ShareProviderInfo {
            id: ShareProvider::TailscaleFunnel,
            name: "Tailscale Funnel".into(),
            available: ts_available,
            active: funnel_running.is_some(),
            public_base_url: funnel_running
                .clone()
                .or_else(|| ts_dns.as_ref().map(|d| format!("https://{d}"))),
            hint: if ts_available {
                Some("Public HTTPS link via Tailscale Funnel (only exposes /s/* share routes).".into())
            } else {
                Some("Install & sign in to Tailscale, then enable Funnel in your tailnet ACLs.".into())
            },
        });

        // 2. zrok (optional open-source tunnel alternative)
        let zrok_installed = command_exists("zrok");
        let zrok_url = self
            .zrok_child
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|(_, u)| u.clone()));
        providers.push(ShareProviderInfo {
            id: ShareProvider::Zrok,
            name: "zrok (optional)".into(),
            available: zrok_installed,
            active: zrok_url.is_some(),
            public_base_url: zrok_url,
            hint: if zrok_installed {
                Some("Uses openziti/zrok public ephemeral share.".into())
            } else {
                Some("Optional: install zrok and run `zrok enable` to use zrok tunnels.".into())
            },
        });

        // 3. Direct Local Wi-Fi / LAN fallback (instant, zero tunnel setup)
        let lan_base = detect_lan_ips()
            .into_iter()
            .next()
            .or_else(detect_tailscale_ip)
            .map(|ip| format!("http://{ip}:{port}"));
        providers.push(ShareProviderInfo {
            id: ShareProvider::LocalLan,
            name: "Local Wi-Fi / LAN".into(),
            available: lan_base.is_some(),
            active: lan_base.is_some(),
            public_base_url: lan_base,
            hint: Some("Works instantly for anyone on the same Wi-Fi/LAN without Tailscale.".into()),
        });

        providers
    }

    /// Starts the chosen tunnel if needed and returns the public base URL (without trailing slash or `/s`).
    pub fn ensure_tunnel(&self, provider: ShareProvider, port: u16) -> Result<String, String> {
        match provider {
            ShareProvider::TailscaleFunnel => {
                let dns = detect_tailscale_dns_name().ok_or_else(|| {
                    "SHARE_TUNNEL_UNAVAILABLE: Tailscale is not running or signed in on this machine."
                        .to_string()
                })?;
                let target = format!("http://127.0.0.1:{port}/s");
                let mut cmd = Command::new("tailscale");
                cmd.args([
                    "funnel",
                    "--bg",
                    "--yes",
                    "--https=443",
                    "--set-path=/s",
                    &target,
                ]);
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);

                let out = cmd.output().map_err(|e| {
                    format!("SHARE_TUNNEL_FAILED: Could not invoke tailscale CLI ({e}).")
                })?;
                if !out.status.success() {
                    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    let detail = if !stderr.is_empty() { stderr } else { stdout };
                    return Err(format!(
                        "SHARE_TUNNEL_FAILED: Tailscale Funnel could not start. {detail}"
                    ));
                }
                let base = format!("https://{dns}");
                if let Ok(mut g) = self.funnel_base_url.lock() {
                    *g = Some(base.clone());
                }
                Ok(base)
            }
            ShareProvider::Zrok => {
                if let Ok(mut guard) = self.zrok_child.lock() {
                    if let Some((ref mut child, ref url)) = *guard {
                        if matches!(child.try_wait(), Ok(None)) {
                            return Ok(url.clone());
                        }
                    }
                    *guard = None;
                }
                if !command_exists("zrok") {
                    return Err(
                        "SHARE_TUNNEL_UNAVAILABLE: `zrok` is not installed in PATH. Use Tailscale Funnel or LAN / Tailnet Direct."
                            .to_string(),
                    );
                }
                let mut cmd = Command::new("zrok");
                cmd.args([
                    "share",
                    "public",
                    "--headless",
                    "--backend-mode",
                    "proxy",
                    &format!("http://127.0.0.1:{port}"),
                ])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);

                let mut child = cmd
                    .spawn()
                    .map_err(|e| format!("SHARE_TUNNEL_FAILED: Could not start zrok ({e})."))?;

                // Read a brief startup window from stderr/stdout to capture the generated share URL
                let found_url = std::thread::scope(|s| {
                    let stderr = child.stderr.take();
                    let stdout = child.stdout.take();
                    let h1 = s.spawn(move || stderr.and_then(read_zrok_url));
                    let h2 = s.spawn(move || stdout.and_then(read_zrok_url));
                    h1.join().ok().flatten().or_else(|| h2.join().ok().flatten())
                });

                let base = match found_url {
                    Some(u) => u.trim_end_matches('/').to_string(),
                    None => {
                        let _ = child.kill();
                        return Err(
                            "SHARE_TUNNEL_FAILED: zrok started but did not print a public URL. Run `zrok status` in a terminal to verify setup."
                                .to_string(),
                        );
                    }
                };
                if let Ok(mut guard) = self.zrok_child.lock() {
                    *guard = Some((child, base.clone()));
                }
                Ok(base)
            }
            ShareProvider::LocalLan => detect_lan_ips()
                .into_iter()
                .next()
                .or_else(detect_tailscale_ip)
                .map(|ip| format!("http://{ip}:{port}"))
                .ok_or_else(|| "Could not determine a local Wi-Fi/LAN or Tailscale IP for this device.".into()),
        }
    }

    pub fn stop_tunnel(&self, provider: ShareProvider) -> Result<(), String> {
        match provider {
            ShareProvider::TailscaleFunnel => {
                let mut cmd = Command::new("tailscale");
                cmd.args(["funnel", "--https=443", "--set-path=/s", "off"]);
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);
                let _ = cmd.output();
                if let Ok(mut g) = self.funnel_base_url.lock() {
                    *g = None;
                }
                Ok(())
            }
            ShareProvider::Zrok => {
                if let Ok(mut guard) = self.zrok_child.lock() {
                    if let Some((mut child, _)) = guard.take() {
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                }
                Ok(())
            }
            ShareProvider::LocalLan => Ok(()),
        }
    }
}

impl Drop for ShareManager {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.zrok_child.lock() {
            if let Some((mut child, _)) = guard.take() {
                let _ = child.kill();
            }
        }
    }
}

fn read_zrok_url<R: std::io::Read>(reader: R) -> Option<String> {
    use std::io::{BufRead, BufReader};
    let buf = BufReader::new(reader);
    for line in buf.lines().take(30).flatten() {
        if let Some(pos) = line.find("https://") {
            let candidate: String = line[pos..]
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != '"' && *c != '\'' && *c != ',')
                .collect();
            if candidate.contains(".zrok.io") || candidate.len() > 12 {
                return Some(candidate);
            }
        }
    }
    None
}

fn command_exists(name: &str) -> bool {
    let mut cmd = Command::new(name);
    cmd.arg("version")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.status().is_ok()
}

pub fn detect_tailscale_dns_name() -> Option<String> {
    let mut cmd = Command::new("tailscale");
    cmd.args(["status", "--json"]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    val.get("Self")
        .and_then(|s| s.get("DNSName"))
        .and_then(|d| d.as_str())
        .map(|s| s.trim().trim_end_matches('.').to_string())
        .filter(|s| !s.is_empty())
}

fn detect_active_funnel_url() -> Option<String> {
    let mut cmd = Command::new("tailscale");
    cmd.args(["funnel", "status", "--json"]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    if text.contains("/s") {
        detect_tailscale_dns_name().map(|d| format!("https://{d}"))
    } else {
        None
    }
}

pub fn mint_share_token() -> String {
    let mut bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn hash_pin(token: &str, pin: &str) -> String {
    let input = format!("muxy-share-pin:{token}:{}", pin.trim());
    blake3::hash(input.as_bytes()).to_hex().to_string()
}

pub fn verify_pin(token: &str, pin: &str, expected_hash: &str) -> bool {
    let actual = hash_pin(token, pin);
    constant_time_eq(actual.as_bytes(), expected_hash.as_bytes())
}

pub fn make_session_cookie_value(token: &str, pin_hash: &str) -> String {
    let input = format!("muxy-share-sess:{token}:{pin_hash}");
    blake3::hash(input.as_bytes()).to_hex().to_string()
}

pub fn verify_session_cookie_value(token: &str, pin_hash: &str, candidate: &str) -> bool {
    let expected = make_session_cookie_value(token, pin_hash);
    constant_time_eq(expected.as_bytes(), candidate.trim().as_bytes())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn format_bytes_human(bytes: i64) -> String {
    if bytes <= 0 {
        return "0 B".into();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    let mut idx = 0;
    while val >= 1024.0 && idx < units.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if val >= 100.0 || idx == 0 {
        format!("{val:.0} {}", units[idx])
    } else {
        format!("{val:.1} {}", units[idx])
    }
}

pub fn render_error_page(title: &str, message: &str) -> String {
    let t = html_escape(title);
    let m = html_escape(message);
    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{t} — Muxy</title>
<style>
body{{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;background:#0d1014;color:#e6edf3;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;padding:24px;box-sizing:border-box}}
.card{{max-width:440px;width:100%;background:#161b22;border:1px solid rgba(255,255,255,.08);border-radius:20px;padding:28px;text-align:center}}
.brand{{font-size:12px;letter-spacing:.14em;text-transform:uppercase;color:#8d98a5;margin-bottom:12px}}
h1{{margin:0 0 10px;font-size:22px}}
p{{margin:0;color:#8d98a5;font-size:14px;line-height:1.5}}
</style></head><body><div class="card"><div class="brand">muxy</div><h1>{t}</h1><p>{m}</p></div></body></html>"#
    )
}

pub fn render_pin_page(token: &str, title: &str, bad_pin: bool) -> String {
    let t = html_escape(title);
    let tok = html_escape(token);
    let err = if bad_pin {
        r#"<div class="err">Incorrect PIN. Please try again.</div>"#
    } else {
        ""
    };
    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{t} — Muxy</title>
<style>
body{{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;background:#0d1014;color:#e6edf3;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;padding:24px;box-sizing:border-box}}
.card{{max-width:400px;width:100%;background:#161b22;border:1px solid rgba(255,255,255,.08);border-radius:20px;padding:28px}}
.brand{{font-size:12px;letter-spacing:.14em;text-transform:uppercase;color:#8d98a5;margin-bottom:10px}}
h1{{margin:0 0 6px;font-size:20px}}
p{{margin:0 0 18px;color:#8d98a5;font-size:13px}}
input{{width:100%;box-sizing:border-box;padding:12px 14px;border-radius:12px;border:1px solid rgba(255,255,255,.14);background:#0d1014;color:#e6edf3;font-size:16px;letter-spacing:.2em;text-align:center;outline:none}}
input:focus{{border-color:#e6edf3}}
button{{margin-top:12px;width:100%;padding:12px;border-radius:999px;border:none;background:#e6edf3;color:#0d1014;font-weight:700;font-size:14px;cursor:pointer}}
button:hover{{opacity:.92}}
.err{{margin-bottom:12px;padding:10px 12px;border-radius:10px;background:rgba(248,113,113,.14);color:#fca5a5;font-size:13px}}
</style></head><body><div class="card"><div class="brand">muxy share</div><h1>{t}</h1><p>This shared video is protected by a PIN.</p>{err}
<form method="post" action="/s/{tok}/unlock"><input name="pin" type="password" inputmode="numeric" autocomplete="one-time-code" placeholder="Enter PIN" required autofocus><button type="submit">Unlock &amp; Watch</button></form></div></body></html>"#
    )
}

pub fn render_watch_page(
    link: &ShareLink,
    subtitles: &[(String, String)],
    expires_label: &str,
    use_compat: bool,
    compat_available: bool,
    stream_note: &str,
) -> String {
    let t = html_escape(&link.title);
    let tok = html_escape(&link.token);
    let size = format_bytes_human(link.size_bytes);
    let exp = html_escape(expires_label);
    let note = html_escape(stream_note);
    let video_src = if use_compat {
        format!("/s/{tok}/compat")
    } else {
        format!("/s/{tok}/stream")
    };
    let toggle_btn = if compat_available {
        if use_compat {
            format!(r#"<a class="pill link" href="/s/{tok}?mode=orig">Try Original</a>"#)
        } else {
            format!(r#"<a class="pill link" href="/s/{tok}?mode=compat">Compat Mode</a>"#)
        }
    } else {
        String::new()
    };
    let controls_list = if link.allow_download {
        ""
    } else {
        r#" controlsList="nodownload""#
    };
    let tracks_html: String = subtitles
        .iter()
        .enumerate()
        .map(|(i, (sub_id, label))| {
            let sid = html_escape(sub_id);
            let lbl = html_escape(label);
            let def = if i == 0 { " default" } else { "" };
            format!(r#"<track kind="subtitles" src="/s/{tok}/sub/{sid}" label="{lbl}"{def}>"#)
        })
        .collect();
    let dl_button = if link.allow_download {
        format!(r#"<a class="btn" href="/s/{tok}/download">Download ({size})</a>"#)
    } else {
        r#"<span class="pill">Watch only</span>"#.to_string()
    };
    let fallback_link = if compat_available && !use_compat {
        format!(r#" <a href="/s/{tok}?mode=compat" style="color:#e6edf3;text-decoration:underline">Switch to Compatible Stream</a>"#)
    } else {
        String::new()
    };

    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{t} — Muxy</title>
<style>
body{{margin:0;min-height:100vh;background:#0d1014;color:#e6edf3;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;display:flex;flex-direction:column}}
header{{display:flex;align-items:center;justify-content:space-between;gap:12px;padding:16px 24px;border-bottom:1px solid rgba(255,255,255,.06);background:#0a0d11;flex-wrap:wrap}}
.brand{{font-weight:800;font-size:17px;letter-spacing:-.02em}}
.meta{{display:flex;align-items:center;gap:10px;flex-wrap:wrap}}
.pill{{font-size:12px;color:#8d98a5;background:#1f2731;padding:6px 12px;border-radius:999px;border:1px solid rgba(255,255,255,.08);text-decoration:none}}
.pill.link:hover{{color:#e6edf3;border-color:rgba(255,255,255,.24)}}
.btn{{font-size:13px;font-weight:600;color:#0d1014;background:#e6edf3;padding:7px 16px;border-radius:999px;text-decoration:none}}
.btn:hover{{opacity:.92}}
main{{flex:1;display:flex;flex-direction:column;align-items:center;justify-content:center;padding:24px;gap:16px}}
.player-wrap{{width:100%;max-width:1120px;background:#000;border-radius:16px;overflow:hidden;border:1px solid rgba(255,255,255,.08);box-shadow:0 24px 80px rgba(0,0,0,.6)}}
video{{width:100%;max-height:74vh;display:block;background:#000}}
.info{{width:100%;max-width:1120px;display:flex;flex-wrap:wrap;align-items:baseline;justify-content:space-between;gap:8px}}
h1{{margin:0;font-size:20px;font-weight:700}}
.sub{{color:#8d98a5;font-size:13px}}
.err{{display:none;width:100%;max-width:1120px;box-sizing:border-box;padding:12px 16px;border-radius:12px;background:rgba(248,113,113,.14);border:1px solid rgba(248,113,113,.3);color:#fca5a5;font-size:13px}}
</style></head><body>
<header><div class="brand">muxy</div><div class="meta">{toggle_btn}<span class="pill">Expires {exp}</span>{dl_button}</div></header>
<main>
<div class="player-wrap"><video id="mxv" controls playsinline preload="metadata"{controls_list} src="{video_src}">{tracks_html}</video></div>
<div id="mxerr" class="err">Your browser could not play this stream directly.{fallback_link}</div>
<div class="info"><h1>{t}</h1><span class="sub">{size} · {note}</span></div>
</main>
<script>
(function(){{
  var v=document.getElementById('mxv'), e=document.getElementById('mxerr');
  if(!v||!e) return;
  v.addEventListener('error', function(){{ e.style.display='block'; }});
}})();
</script></body></html>"#
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaProbe {
    pub video_codec: Option<String>,
    pub pix_fmt: Option<String>,
    pub audio_codec: Option<String>,
    pub has_audio: bool,
    pub needs_video_transcode: bool,
    pub needs_audio_transcode: bool,
    pub needs_remux: bool,
}

pub fn classify_media_probe(
    ext: &str,
    video_codec: Option<&str>,
    pix_fmt: Option<&str>,
    audio_codec: Option<&str>,
) -> MediaProbe {
    let ext_lc = ext.trim().trim_start_matches('.').to_lowercase();
    let vc = video_codec.map(|s| s.to_lowercase());
    let pf = pix_fmt.map(|s| s.to_lowercase());
    let ac = audio_codec.map(|s| s.to_lowercase());
    let has_audio = ac.is_some();

    let browser_video_ok = matches!(vc.as_deref(), Some("h264") | Some("vp8") | Some("vp9") | Some("av1"))
        && matches!(pf.as_deref(), None | Some("yuv420p") | Some("yuvj420p"));
    let needs_video_transcode = vc.is_some() && !browser_video_ok;

    // Browsers reliably decode AAC / MP3 / Opus / Vorbis (not PCM/LPCM, AC-3, E-AC-3, DTS, TrueHD)
    let browser_audio_ok = !has_audio
        || matches!(ac.as_deref(), Some("aac") | Some("mp3") | Some("opus") | Some("vorbis"));
    let needs_audio_transcode = has_audio && !browser_audio_ok;

    let browser_container_ok = matches!(ext_lc.as_str(), "mp4" | "m4v" | "webm");
    let needs_remux = !browser_container_ok || needs_video_transcode || needs_audio_transcode;

    MediaProbe {
        video_codec: vc,
        pix_fmt: pf,
        audio_codec: ac,
        has_audio,
        needs_video_transcode,
        needs_audio_transcode,
        needs_remux,
    }
}

pub fn ffmpeg_available() -> bool {
    let mut cmd = Command::new("ffmpeg");
    cmd.arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

pub fn probe_media(path: &std::path::Path) -> Option<MediaProbe> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    let mut cmd = Command::new("ffprobe");
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        "stream=codec_type,codec_name,pix_fmt",
        "-of",
        "json",
    ])
    .arg(path);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let streams = val.get("streams")?.as_array()?;
    let mut vc: Option<&str> = None;
    let mut pf: Option<&str> = None;
    let mut ac: Option<&str> = None;
    for s in streams {
        match s.get("codec_type").and_then(|x| x.as_str()) {
            Some("video") if vc.is_none() => {
                vc = s.get("codec_name").and_then(|x| x.as_str());
                pf = s.get("pix_fmt").and_then(|x| x.as_str());
            }
            Some("audio") if ac.is_none() => {
                ac = s.get("codec_name").and_then(|x| x.as_str());
            }
            _ => {}
        }
    }
    Some(classify_media_probe(ext, vc, pf, ac))
}

pub fn build_compat_ffmpeg_cmd(path: &std::path::Path, probe: &MediaProbe) -> Command {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error", "-i"])
        .arg(path)
        .args(["-map", "0:v:0", "-map", "0:a:0?", "-sn", "-dn"]);

    if probe.needs_video_transcode {
        cmd.args([
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "23",
            "-pix_fmt",
            "yuv420p",
        ]);
    } else {
        cmd.args(["-c:v", "copy"]);
    }

    if probe.has_audio {
        if probe.needs_audio_transcode {
            cmd.args(["-c:a", "aac", "-b:a", "192k", "-ac", "2"]);
        } else {
            cmd.args(["-c:a", "copy"]);
        }
    }

    cmd.args([
        "-max_muxing_queue_size",
        "1024",
        "-movflags",
        "frag_keyframe+empty_moov+default_base_moof",
        "-f",
        "mp4",
        "pipe:1",
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::null());

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_hash_and_session_cookie_verify_strictly() {
        let tok = "abcdef123456";
        let hash = hash_pin(tok, "4321");
        assert!(verify_pin(tok, "4321", &hash));
        assert!(!verify_pin(tok, "9999", &hash));
        assert!(!verify_pin("other-token", "4321", &hash));

        let cookie = make_session_cookie_value(tok, &hash);
        assert!(verify_session_cookie_value(tok, &hash, &cookie));
        assert!(!verify_session_cookie_value(tok, &hash, "forged"));
    }

    #[test]
    fn watch_page_respects_watch_only_mode() {
        let link = ShareLink {
            token: "tok123".into(),
            item_id: "i1".into(),
            owner_device_id: "d1".into(),
            title: "Test <Movie>".into(),
            file_name: "test.mp4".into(),
            size_bytes: 2 * 1024 * 1024,
            allow_download: false,
            has_pin: false,
            provider: ShareProvider::LocalLan,
            public_url: None,
            created_at_ms: 0,
            expires_at_ms: 3_600_000,
            revoked: false,
            view_count: 0,
            last_accessed_ms: None,
        };
        let html_ro = render_watch_page(&link, &[], "in 1h", false, true, "Direct lossless stream");
        assert!(html_ro.contains("Test &lt;Movie&gt;"));
        assert!(html_ro.contains("nodownload"));
        assert!(html_ro.contains("/s/tok123/stream"));
        assert!(!html_ro.contains("/s/tok123/download"));

        let html_compat = render_watch_page(&link, &[], "in 1h", true, true, "Compatible stream (AAC audio)");
        assert!(html_compat.contains("/s/tok123/compat"));

        let mut link_dl = link.clone();
        link_dl.allow_download = true;
        let html_dl = render_watch_page(&link_dl, &[], "in 1h", false, false, "Direct lossless stream");
        assert!(html_dl.contains("/s/tok123/download"));
    }

    #[test]
    fn classifies_browser_compat_codecs_accurately() {
        // MOV with H.264 + 24-bit PCM -> lossless video copy + AAC audio transcode
        let mov = classify_media_probe("mov", Some("h264"), Some("yuv420p"), Some("pcm_s24le"));
        assert!(mov.needs_remux);
        assert!(!mov.needs_video_transcode);
        assert!(mov.needs_audio_transcode);

        // MKV with HEVC 10-bit + Opus -> video H.264 transcode + audio copy
        let mkv = classify_media_probe("mkv", Some("hevc"), Some("yuv420p10le"), Some("opus"));
        assert!(mkv.needs_remux);
        assert!(mkv.needs_video_transcode);
        assert!(!mkv.needs_audio_transcode);

        // MP4 with H.264 + AAC -> direct lossless play
        let mp4 = classify_media_probe("mp4", Some("h264"), Some("yuv420p"), Some("aac"));
        assert!(!mp4.needs_remux);
        assert!(!mp4.needs_video_transcode);
        assert!(!mp4.needs_audio_transcode);
    }
}
