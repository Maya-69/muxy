use crate::db::Database;
use crate::media::is_watched;
use crate::models::{now_ms, MpvChapter, MpvState, MpvTrack, PlaybackSource, WatchProgress};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use uuid::Uuid;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Resolves the best available `mpv` binary:
/// 1. Bundled sidecar next to `muxy.exe` (or `binaries/mpv-*` in dev tree)
/// 2. `<app_data_dir>/bin/mpv(.exe)`
/// 3. System `PATH`
/// 4. WinGet / common Windows or Linux install paths
pub fn find_mpv(app_data_dir: &Path) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) { "mpv.exe" } else { "mpv" };

    // 1. Next to current executable (Tauri bundled sidecar)
    if let Ok(cur) = std::env::current_exe() {
        if let Some(dir) = cur.parent() {
            for candidate in [
                exe_name,
                if cfg!(windows) {
                    "mpv-x86_64-pc-windows-msvc.exe"
                } else {
                    "mpv-x86_64-unknown-linux-gnu"
                },
            ] {
                let p = dir.join(candidate);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }

    // 2. Dev repo binaries folder
    for rel in [
        "binaries/mpv-x86_64-pc-windows-msvc.exe",
        "desktop/src-tauri/binaries/mpv-x86_64-pc-windows-msvc.exe",
        "binaries/mpv.exe",
        "binaries/mpv",
    ] {
        let p = PathBuf::from(rel);
        if p.is_file() {
            return Some(p);
        }
    }

    // 3. App data bin cache
    let cached = app_data_dir.join("bin").join(exe_name);
    if cached.is_file() {
        return Some(cached);
    }

    // 4. PATH lookup
    let mut cmd = Command::new(exe_name);
    cmd.arg("--version");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    if cmd
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return Some(PathBuf::from(exe_name));
    }

    // 5. Common OS paths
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
                    if name.contains("mpv") {
                        for sub in walkdir::WalkDir::new(entry.path())
                            .max_depth(4)
                            .into_iter()
                            .flatten()
                        {
                            if sub.file_type().is_file()
                                && sub.file_name().to_string_lossy().eq_ignore_ascii_case("mpv.exe")
                            {
                                return Some(sub.into_path());
                            }
                        }
                    }
                }
            }
        }
        for p in [
            r"C:\Program Files\mpv\mpv.exe",
            r"C:\mpv\mpv.exe",
        ] {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Some(pb);
            }
        }
    }

    #[cfg(not(windows))]
    {
        for p in ["/usr/bin/mpv", "/usr/local/bin/mpv", "/opt/homebrew/bin/mpv"] {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Some(pb);
            }
        }
    }

    None
}

fn ipc_endpoint() -> String {
    let id = Uuid::new_v4().simple();
    if cfg!(windows) {
        format!(r"\\.\pipe\muxy-mpv-{id}")
    } else {
        format!("/tmp/muxy-mpv-{id}.sock")
    }
}

/// Sends a single JSON IPC command line to `mpv` and returns its matching response JSON.
fn ipc_send_raw(ipc_path: &str, cmd_json: &Value, req_id: u64) -> Result<Value, String> {
    let mut payload = cmd_json.clone();
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("request_id".into(), json!(req_id));
    }
    let line = format!("{}\n", payload);

    #[cfg(windows)]
    let (mut writer, reader) = {
        let f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(ipc_path)
            .map_err(|e| format!("mpv IPC pipe unavailable: {e}"))?;
        let r = f.try_clone().map_err(|e| e.to_string())?;
        (f, BufReader::new(r))
    };

    #[cfg(unix)]
    let (mut writer, reader) = {
        let s = std::os::unix::net::UnixStream::connect(ipc_path)
            .map_err(|e| format!("mpv IPC socket unavailable: {e}"))?;
        let _ = s.set_read_timeout(Some(Duration::from_millis(800)));
        let _ = s.set_write_timeout(Some(Duration::from_millis(800)));
        let r = s.try_clone().map_err(|e| e.to_string())?;
        (s, BufReader::new(r))
    };

    writer
        .write_all(line.as_bytes())
        .and_then(|_| writer.flush())
        .map_err(|e| format!("mpv IPC write failed: {e}"))?;

    for line_res in reader.lines().take(20) {
        let Ok(raw) = line_res else {
            break;
        };
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            if val.get("request_id").and_then(|v| v.as_u64()) == Some(req_id) {
                return Ok(val);
            }
        }
    }
    Err("No matching IPC response from mpv".into())
}

/// Sends a batch of JSON IPC commands over a single pipe/socket connection and collects responses by request_id.
fn ipc_send_batch(ipc_path: &str, commands: &[(u64, Value)]) -> Result<std::collections::HashMap<u64, Value>, String> {
    use std::collections::HashMap;
    if commands.is_empty() {
        return Ok(HashMap::new());
    }
    let mut batch = String::new();
    for (req_id, cmd_json) in commands {
        let mut payload = cmd_json.clone();
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("request_id".into(), json!(*req_id));
        }
        batch.push_str(&payload.to_string());
        batch.push('\n');
    }

    #[cfg(windows)]
    let (mut writer, reader) = {
        let f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(ipc_path)
            .map_err(|e| format!("mpv IPC pipe unavailable: {e}"))?;
        let r = f.try_clone().map_err(|e| e.to_string())?;
        (f, BufReader::new(r))
    };

    #[cfg(unix)]
    let (mut writer, reader) = {
        let s = std::os::unix::net::UnixStream::connect(ipc_path)
            .map_err(|e| format!("mpv IPC socket unavailable: {e}"))?;
        let _ = s.set_read_timeout(Some(Duration::from_millis(800)));
        let _ = s.set_write_timeout(Some(Duration::from_millis(800)));
        let r = s.try_clone().map_err(|e| e.to_string())?;
        (s, BufReader::new(r))
    };

    writer
        .write_all(batch.as_bytes())
        .and_then(|_| writer.flush())
        .map_err(|e| format!("mpv IPC batch write failed: {e}"))?;

    let mut out = HashMap::with_capacity(commands.len());
    let expected = commands.len();
    for line_res in reader.lines().take(expected + 64) {
        let Ok(raw) = line_res else {
            break;
        };
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            if let Some(id) = val.get("request_id").and_then(|v| v.as_u64()) {
                out.insert(id, val);
                if out.len() >= expected {
                    break;
                }
            }
        }
    }
    Ok(out)
}

pub fn parse_track_list(val: &Value) -> (Vec<MpvTrack>, Vec<MpvTrack>) {
    let mut audio = Vec::new();
    let mut subs = Vec::new();
    let Some(arr) = val.as_array() else {
        return (audio, subs);
    };
    for t in arr {
        let kind = t.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let id = t.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
        let lang = t.get("lang").and_then(|v| v.as_str()).map(str::to_string);
        let title = t.get("title").and_then(|v| v.as_str()).map(str::to_string);
        let codec = t.get("codec").and_then(|v| v.as_str()).map(str::to_string);
        let selected = t.get("selected").and_then(|v| v.as_bool()).unwrap_or(false);
        let external = t.get("external").and_then(|v| v.as_bool()).unwrap_or(false);
        let display = match (&title, &lang, &codec) {
            (Some(ti), Some(la), _) if !ti.is_empty() => format!("{ti} ({la})"),
            (Some(ti), None, _) if !ti.is_empty() => ti.clone(),
            (None, Some(la), Some(co)) => format!("{} ({co})", la.to_uppercase()),
            (None, Some(la), None) => la.to_uppercase(),
            (None, None, Some(co)) => format!("Track {id} ({co})"),
            _ => format!("Track {id}"),
        };
        let track = MpvTrack {
            id,
            title: display,
            lang,
            codec,
            selected,
            external,
        };
        match kind {
            "audio" => audio.push(track),
            "sub" => subs.push(track),
            _ => {}
        }
    }
    (audio, subs)
}

pub fn parse_chapter_list(val: &Value) -> Vec<MpvChapter> {
    let Some(arr) = val.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .enumerate()
        .map(|(idx, c)| {
            let title = c
                .get("title")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("Chapter {}", idx + 1));
            let time_sec = c.get("time").and_then(|v| v.as_f64()).unwrap_or(0.0);
            MpvChapter {
                index: idx,
                title,
                time_sec,
            }
        })
        .collect()
}

#[cfg(windows)]
mod win_embed {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    pub type Hwnd = *mut c_void;

    const WS_CHILD: u32 = 0x4000_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;
    const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
    const WS_CLIPCHILDREN: u32 = 0x0200_0000;

    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_SHOWWINDOW: u32 = 0x0040;
    const SWP_HIDEWINDOW: u32 = 0x0080;
    const HWND_TOP: Hwnd = 0 as Hwnd;

    #[link(name = "user32")]
    extern "system" {
        fn CreateWindowExW(
            ex_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: Hwnd,
            menu: Hwnd,
            instance: Hwnd,
            param: *mut c_void,
        ) -> Hwnd;
        fn DestroyWindow(hwnd: Hwnd) -> i32;
        fn SetWindowPos(
            hwnd: Hwnd,
            insert_after: Hwnd,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }

    pub fn create_child(parent_hwnd: isize, x: i32, y: i32, w: i32, h: i32) -> Option<isize> {
        // Built-in "STATIC" class creates a zero-overhead borderless black child HWND
        let class_name: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let style = WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN;
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                null(),
                style,
                x.max(0),
                y.max(0),
                w.max(16),
                h.max(16),
                parent_hwnd as Hwnd,
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        if hwnd.is_null() {
            None
        } else {
            unsafe {
                SetWindowPos(
                    hwnd,
                    HWND_TOP,
                    x.max(0),
                    y.max(0),
                    w.max(16),
                    h.max(16),
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            Some(hwnd as isize)
        }
    }

    pub fn set_bounds(child_hwnd: isize, x: i32, y: i32, w: i32, h: i32, visible: bool) {
        if child_hwnd == 0 {
            return;
        }
        let flags = SWP_NOACTIVATE | if visible { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
        unsafe {
            SetWindowPos(
                child_hwnd as Hwnd,
                HWND_TOP,
                x,
                y,
                w.max(1),
                h.max(1),
                flags,
            );
        }
    }

    pub fn destroy(child_hwnd: isize) {
        if child_hwnd != 0 {
            unsafe {
                let _ = DestroyWindow(child_hwnd as Hwnd);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

struct ActiveSession {
    child: Child,
    ipc_path: String,
    source: PlaybackSource,
    stop_flag: Arc<AtomicBool>,
    embed_hwnd: Option<isize>,
}

pub struct MpvController {
    app_data_dir: PathBuf,
    active: Mutex<Option<ActiveSession>>,
    state: Arc<Mutex<MpvState>>,
    req_seq: AtomicU64,
}

impl MpvController {
    pub fn new(app_data_dir: &Path) -> Self {
        Self {
            app_data_dir: app_data_dir.to_path_buf(),
            active: Mutex::new(None),
            state: Arc::new(Mutex::new(MpvState::idle())),
            req_seq: AtomicU64::new(1),
        }
    }

    pub fn is_available(&self) -> bool {
        find_mpv(&self.app_data_dir).is_some()
    }

    pub fn current_state(&self) -> MpvState {
        let mut st = self.state.lock().unwrap().clone();
        st.mpv_available = self.is_available();
        st
    }

    fn next_id(&self) -> u64 {
        self.req_seq.fetch_add(1, Ordering::Relaxed)
    }

    pub fn stop(&self, db: &Database, port: u16) {
        let taken = self.active.lock().unwrap().take();
        if let Some(mut sess) = taken {
            sess.stop_flag.store(true, Ordering::Relaxed);
            // Save final progress before terminating mpv
            let snap = self.state.lock().unwrap().clone();
            persist_state_progress(db, port, &sess.source.canonical_key, snap.position_sec, snap.duration_sec);
            let _ = ipc_send_raw(&sess.ipc_path, &json!({ "command": ["quit"] }), self.next_id());
            std::thread::sleep(Duration::from_millis(80));
            let _ = sess.child.kill();
            let _ = sess.child.wait();
            #[cfg(windows)]
            if let Some(hwnd) = sess.embed_hwnd {
                win_embed::destroy(hwnd);
            }
            #[cfg(unix)]
            let _ = std::fs::remove_file(&sess.ipc_path);
        }
        let mut st = self.state.lock().unwrap();
        *st = MpvState::idle();
        st.mpv_available = self.is_available();
    }

    pub fn set_bounds(&self, bounds: MpvBounds, visible: bool) {
        #[cfg(windows)]
        {
            if let Some(sess) = self.active.lock().unwrap().as_ref() {
                if let Some(hwnd) = sess.embed_hwnd {
                    win_embed::set_bounds(hwnd, bounds.x, bounds.y, bounds.width, bounds.height, visible);
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (bounds, visible);
        }
    }

    pub fn start(
        self: &Arc<Self>,
        db: Arc<Database>,
        port: u16,
        source: PlaybackSource,
        parent_hwnd: Option<isize>,
        bounds: Option<MpvBounds>,
    ) -> Result<MpvState, String> {
        let Some(mpv_bin) = find_mpv(&self.app_data_dir) else {
            return Err("mpv is not installed or bundled yet.".into());
        };

        // Close any previous playback session cleanly
        self.stop(&db, port);

        // On Windows, create a borderless child HWND inside the Muxy window so mpv plays inline!
        #[cfg(windows)]
        let embed_hwnd: Option<isize> = match (parent_hwnd, bounds) {
            (Some(parent), Some(b)) if parent != 0 && b.width > 16 && b.height > 16 => {
                win_embed::create_child(parent, b.x, b.y, b.width, b.height)
            }
            _ => None,
        };
        #[cfg(not(windows))]
        let embed_hwnd: Option<isize> = {
            let _ = (parent_hwnd, bounds);
            None
        };

        let ipc_path = ipc_endpoint();
        let mut cmd = Command::new(&mpv_bin);
        cmd.arg(format!("--input-ipc-server={ipc_path}"))
            .arg(format!("--force-media-title={}", source.title))
            .arg("--ytdl=no")
            .arg("--hwdec=auto-safe")
            .arg("--cache=yes")
            .arg("--cache-secs=25")
            .arg("--cache-pause=yes")
            .arg("--cache-pause-wait=1")
            .arg("--stream-buffer-size=1MiB")
            .arg("--demuxer-readahead-secs=20")
            .arg("--demuxer-max-bytes=128MiB")
            .arg("--demuxer-max-back-bytes=40MiB")
            .arg("--hr-seek-framedrop=yes")
            .arg("--network-timeout=15")
            .arg("--demuxer-lavf-o=reconnect=1,reconnect_streamed=1,reconnect_delay_max=5")
            .arg("--sub-auto=fuzzy")
            .arg("--audio-file-auto=fuzzy")
            .arg("--keep-open=no");

        if let Some(wid) = embed_hwnd {
            cmd.arg(format!("--wid={wid}"))
                .arg("--no-border")
                .arg("--osc=no")
                .arg("--osd-bar=no")
                .arg("--cursor-autohide=1000");
        } else {
            cmd.arg("--osc=yes").arg("--osd-bar=yes");
        }

        if source.position_ms > 5_000 {
            let start_sec = (source.position_ms as f64 / 1000.0).max(0.0);
            cmd.arg(format!("--start={start_sec:.1}"));
        }

        // Attach discovered sidecar subtitles (for local or HTTP-streamed items)
        let base_url = source.stream_url.split("/api/v1/stream/").next().unwrap_or("");
        let token = source
            .stream_url
            .split("token=")
            .nth(1)
            .unwrap_or("");
        for sub in &source.subtitles {
            if !base_url.is_empty() && !token.is_empty() {
                cmd.arg(format!(
                    "--sub-file={base_url}/api/v1/subtitles/{}/{}?token={token}",
                    source.item_id, sub.id
                ));
            }
        }

        cmd.arg(&source.stream_url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let child = cmd
            .spawn()
            .map_err(|e| format!("Failed to launch mpv ({}): {e}", mpv_bin.display()))?;

        let stop_flag = Arc::new(AtomicBool::new(false));
        let initial = MpvState {
            running: true,
            mpv_available: true,
            item_id: Some(source.item_id.clone()),
            canonical_key: Some(source.canonical_key.clone()),
            title: Some(source.title.clone()),
            device_name: Some(source.device_name.clone()),
            stream_url: Some(source.stream_url.clone()),
            paused: false,
            position_sec: source.position_ms as f64 / 1000.0,
            duration_sec: source.duration_ms as f64 / 1000.0,
            volume: 100.0,
            muted: false,
            speed: 1.0,
            sub_delay: 0.0,
            audio_delay: 0.0,
            hwdec: "auto-safe".into(),
            audio_tracks: Vec::new(),
            sub_tracks: Vec::new(),
            chapters: Vec::new(),
            error: None,
        };
        *self.state.lock().unwrap() = initial.clone();

        *self.active.lock().unwrap() = Some(ActiveSession {
            child,
            ipc_path: ipc_path.clone(),
            source: source.clone(),
            stop_flag: stop_flag.clone(),
            embed_hwnd,
        });

        // Background poller updates live tracks/chapters/position and syncs watch progress to SQLite
        let ctrl = self.clone();
        let db_bg = db.clone();
        std::thread::spawn(move || {
            let mut last_save = std::time::Instant::now();
            // Brief startup wait for mpv IPC pipe/socket creation
            for _ in 0..25 {
                if stop_flag.load(Ordering::Relaxed) {
                    return;
                }
                if ipc_send_raw(&ipc_path, &json!({ "command": ["get_property", "pid"] }), ctrl.next_id()).is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(120));
            }

            while !stop_flag.load(Ordering::Relaxed) {
                let exited = {
                    let mut guard = ctrl.active.lock().unwrap();
                    match guard.as_mut() {
                        Some(s) => matches!(s.child.try_wait(), Ok(Some(_)) | Err(_)),
                        None => true,
                    }
                };
                if exited {
                    let snap = ctrl.state.lock().unwrap().clone();
                    persist_state_progress(&db_bg, port, &source.canonical_key, snap.position_sec, snap.duration_sec);
                    let ended_hwnd = ctrl.active.lock().unwrap().take().and_then(|s| s.embed_hwnd);
                    #[cfg(windows)]
                    if let Some(hwnd) = ended_hwnd {
                        win_embed::destroy(hwnd);
                    }
                    let mut st = ctrl.state.lock().unwrap();
                    *st = MpvState::idle();
                    st.mpv_available = ctrl.is_available();
                    #[cfg(unix)]
                    let _ = std::fs::remove_file(&ipc_path);
                    break;
                }

                let props = [
                    "pause",
                    "time-pos",
                    "duration",
                    "volume",
                    "mute",
                    "speed",
                    "sub-delay",
                    "audio-delay",
                    "hwdec-current",
                    "hwdec",
                    "track-list",
                    "chapter-list",
                ];
                let batch_reqs: Vec<(u64, Value)> = props
                    .iter()
                    .map(|p| (ctrl.next_id(), json!({ "command": ["get_property", *p] })))
                    .collect();
                let replies = ipc_send_batch(&ipc_path, &batch_reqs).unwrap_or_default();
                let get_idx = |i: usize| -> Option<Value> {
                    replies
                        .get(&batch_reqs[i].0)
                        .and_then(|v| v.get("data").cloned())
                };

                let paused = get_idx(0).and_then(|v| v.as_bool());
                let pos = get_idx(1).and_then(|v| v.as_f64());
                let dur = get_idx(2).and_then(|v| v.as_f64());
                let vol = get_idx(3).and_then(|v| v.as_f64());
                let muted = get_idx(4).and_then(|v| v.as_bool());
                let speed = get_idx(5).and_then(|v| v.as_f64());
                let sub_delay = get_idx(6).and_then(|v| v.as_f64());
                let audio_delay = get_idx(7).and_then(|v| v.as_f64());
                let hwdec = get_idx(8)
                    .or_else(|| get_idx(9))
                    .and_then(|v| v.as_str().map(str::to_string));
                let tracks = get_idx(10).map(|v| parse_track_list(&v));
                let chapters = get_idx(11).map(|v| parse_chapter_list(&v));

                let (save_pos, save_dur) = {
                    let mut st = ctrl.state.lock().unwrap();
                    if let Some(p) = paused {
                        st.paused = p;
                    }
                    if let Some(p) = pos {
                        st.position_sec = p.max(0.0);
                    }
                    if let Some(d) = dur {
                        st.duration_sec = d.max(0.0);
                    }
                    if let Some(v) = vol {
                        st.volume = v.clamp(0.0, 150.0);
                    }
                    if let Some(m) = muted {
                        st.muted = m;
                    }
                    if let Some(s) = speed {
                        st.speed = s;
                    }
                    if let Some(sd) = sub_delay {
                        st.sub_delay = sd;
                    }
                    if let Some(ad) = audio_delay {
                        st.audio_delay = ad;
                    }
                    if let Some(hw) = hwdec {
                        st.hwdec = hw;
                    }
                    if let Some((a, s)) = tracks {
                        st.audio_tracks = a;
                        st.sub_tracks = s;
                    }
                    if let Some(c) = chapters {
                        st.chapters = c;
                    }
                    (st.position_sec, st.duration_sec)
                };

                if last_save.elapsed() >= Duration::from_secs(4) && save_dur > 0.0 {
                    last_save = std::time::Instant::now();
                    persist_state_progress(&db_bg, port, &source.canonical_key, save_pos, save_dur);
                }

                std::thread::sleep(Duration::from_millis(450));
            }
        });

        Ok(initial)
    }

    pub fn command(&self, db: &Database, port: u16, action: &str, value: Option<Value>) -> Result<MpvState, String> {
        if action == "stop" {
            self.stop(db, port);
            return Ok(self.current_state());
        }

        let ipc_path = {
            let guard = self.active.lock().unwrap();
            guard
                .as_ref()
                .map(|s| s.ipc_path.clone())
                .ok_or_else(|| "No active mpv playback session.".to_string())?
        };

        let ipc_cmd = match action {
            "toggle_pause" => json!({ "command": ["cycle", "pause"] }),
            "seek" => {
                let sec = value.and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0);
                json!({ "command": ["seek", sec, "absolute"] })
            }
            "seek_rel" => {
                let sec = value.and_then(|v| v.as_f64()).unwrap_or(0.0);
                json!({ "command": ["seek", sec, "relative"] })
            }
            "volume" => {
                let vol = value.and_then(|v| v.as_f64()).unwrap_or(100.0).clamp(0.0, 150.0);
                json!({ "command": ["set_property", "volume", vol] })
            }
            "mute" => json!({ "command": ["cycle", "mute"] }),
            "speed" => {
                let spd = value.and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.25, 3.0);
                json!({ "command": ["set_property", "speed", spd] })
            }
            "audio_track" => {
                let aid = value.and_then(|v| v.as_i64()).unwrap_or(1);
                json!({ "command": ["set_property", "aid", aid] })
            }
            "sub_track" => {
                match value.and_then(|v| v.as_i64()) {
                    Some(id) if id > 0 => json!({ "command": ["set_property", "sid", id] }),
                    _ => json!({ "command": ["set_property", "sid", "no"] }),
                }
            }
            "sub_delay" => {
                let d = value.and_then(|v| v.as_f64()).unwrap_or(0.0);
                json!({ "command": ["set_property", "sub-delay", d] })
            }
            "audio_delay" => {
                let d = value.and_then(|v| v.as_f64()).unwrap_or(0.0);
                json!({ "command": ["set_property", "audio-delay", d] })
            }
            "hwdec" => {
                let mode = value
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_else(|| "auto-safe".into());
                json!({ "command": ["set_property", "hwdec", mode] })
            }
            "fullscreen" => json!({ "command": ["cycle", "fullscreen"] }),
            "screenshot" => json!({ "command": ["screenshot"] }),
            other => return Err(format!("Unsupported mpv command: {other}")),
        };

        let _ = ipc_send_raw(&ipc_path, &ipc_cmd, self.next_id())?;
        Ok(self.current_state())
    }
}

fn persist_state_progress(db: &Database, port: u16, canonical_key: &str, pos_sec: f64, dur_sec: f64) {
    if dur_sec <= 1.0 {
        return;
    }
    let pos_ms = (pos_sec.max(0.0) * 1000.0) as i64;
    let dur_ms = (dur_sec.max(0.0) * 1000.0) as i64;
    let id = db.get_identity(port);
    let _ = db.upsert_progress_lww(&WatchProgress {
        canonical_key: canonical_key.to_string(),
        position_ms: pos_ms,
        duration_ms: dur_ms,
        watched: is_watched(pos_ms, dur_ms),
        updated_at_ms: now_ms(),
        updated_by_device_id: id.device_id,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mpv_audio_and_subtitle_tracks() {
        let raw = json!([
            { "id": 1, "type": "video", "codec": "hevc", "selected": true },
            { "id": 1, "type": "audio", "lang": "jpn", "title": "Japanese", "codec": "opus", "selected": true },
            { "id": 2, "type": "audio", "lang": "eng", "title": "English Dub", "codec": "opus", "selected": false },
            { "id": 1, "type": "sub", "lang": "eng", "title": "Signs & Songs", "codec": "ass", "selected": true, "external": false },
            { "id": 2, "type": "sub", "lang": "eng", "codec": "srt", "selected": false, "external": true }
        ]);
        let (audio, subs) = parse_track_list(&raw);
        assert_eq!(audio.len(), 2);
        assert_eq!(audio[0].title, "Japanese (jpn)");
        assert!(audio[0].selected);
        assert_eq!(audio[1].title, "English Dub (eng)");
        assert_eq!(subs.len(), 2);
        assert_eq!(subs[0].codec.as_deref(), Some("ass"));
        assert!(subs[1].external);
    }

    #[test]
    fn parses_mpv_chapter_list() {
        let raw = json!([
            { "title": "Intro", "time": 0.0 },
            { "title": "", "time": 90.5 }
        ]);
        let ch = parse_chapter_list(&raw);
        assert_eq!(ch.len(), 2);
        assert_eq!(ch[0].title, "Intro");
        assert_eq!(ch[1].title, "Chapter 2");
        assert_eq!(ch[1].time_sec, 90.5);
    }
}
