use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Aria2Status {
    pub gid: String,
    pub status: String,
    pub total_length: u64,
    pub completed_length: u64,
    pub download_speed: u64,
    pub connections: usize,
    pub error_message: Option<String>,
}

struct RunningDaemon {
    child: Child,
    port: u16,
    secret: String,
}

/// Manages a built-in, private `aria2c` JSON-RPC sidecar bound strictly to localhost.
pub struct Aria2Daemon {
    inner: Mutex<Option<RunningDaemon>>,
    session_file: PathBuf,
    client: reqwest::Client,
}

impl Aria2Daemon {
    pub fn new(app_data_dir: &Path) -> Self {
        let _ = std::fs::create_dir_all(app_data_dir);
        let session_file = app_data_dir.join("aria2.session");
        if !session_file.exists() {
            let _ = std::fs::write(&session_file, "");
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(6))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            inner: Mutex::new(None),
            session_file,
            client,
        }
    }

    /// Finds the bundled sidecar binary (or `aria2c` on PATH as dev fallback).
    pub fn find_binary() -> Option<PathBuf> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        let exe_name = if cfg!(windows) { "aria2c.exe" } else { "aria2c" };
        let triple = if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            "aria2c-x86_64-pc-windows-msvc.exe"
        } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            "aria2c-x86_64-unknown-linux-gnu"
        } else {
            exe_name
        };

        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join(exe_name));
                candidates.push(dir.join(triple));
                candidates.push(dir.join("binaries").join(triple));
            }
        }
        candidates.push(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("binaries")
                .join(triple),
        );

        for c in candidates {
            if c.is_file() {
                return Some(c);
            }
        }

        // Dev/packager fallback
        let probe = Command::new("aria2c")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if probe.map(|s| s.success()).unwrap_or(false) {
            return Some(PathBuf::from("aria2c"));
        }
        None
    }

    fn ensure_started(&self) -> Result<(u16, String), String> {
        let mut guard = self.inner.lock().map_err(|e| e.to_string())?;
        if let Some(ref mut d) = *guard {
            if d.child.try_wait().ok().flatten().is_none() {
                return Ok((d.port, d.secret.clone()));
            }
        }

        let bin = Self::find_binary().ok_or_else(|| {
            "TRANSFER_ENGINE_MISSING: Bundled aria2c binary not found. Run scripts/fetch-aria2c before building.".to_string()
        })?;

        let port = pick_free_port()?;
        let mut secret_bytes = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut secret_bytes);
        let secret = hex::encode(secret_bytes);
        let my_pid = std::process::id().to_string();

        let mut cmd = Command::new(&bin);
        cmd.args([
            "--enable-rpc=true",
            "--rpc-listen-all=false",
            &format!("--rpc-listen-port={port}"),
            &format!("--rpc-secret={secret}"),
            "--continue=true",
            "--allow-overwrite=false",
            "--auto-file-renaming=false",
            "--file-allocation=trunc",
            "--min-split-size=4M",
            "--max-tries=0",
            "--retry-wait=2",
            "--timeout=30",
            "--connect-timeout=10",
            "--check-certificate=false",
            "--disable-ipv6=true",
            "--summary-interval=0",
            "--console-log-level=warn",
            "--save-session-interval=5",
            &format!("--save-session={}", self.session_file.display()),
            &format!("--input-file={}", self.session_file.display()),
            &format!("--stop-with-process={my_pid}"),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

        let child = cmd
            .spawn()
            .map_err(|e| format!("Failed to launch bundled aria2c ({}): {e}", bin.display()))?;

        eprintln!("[muxy] started built-in aria2c RPC on 127.0.0.1:{port} ({})", bin.display());
        *guard = Some(RunningDaemon {
            child,
            port,
            secret: secret.clone(),
        });
        Ok((port, secret))
    }

    /// Ensures the daemon is alive and responds to `aria2.getVersion`.
    pub async fn ready(&self) -> Result<(), String> {
        let _ = self.ensure_started()?;
        for _ in 0..20 {
            if self.rpc_call("aria2.getVersion", json!([])).await.is_ok() {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Err("Built-in aria2c RPC did not become ready in time.".into())
    }

    async fn rpc_call(&self, method: &str, mut params: Value) -> Result<Value, String> {
        let (port, secret) = self.ensure_started()?;
        let arr = params
            .as_array_mut()
            .ok_or_else(|| "Invalid RPC params".to_string())?;
        arr.insert(0, json!(format!("token:{secret}")));

        let body = json!({
            "jsonrpc": "2.0",
            "id": "muxy",
            "method": method,
            "params": arr,
        });

        let resp = self
            .client
            .post(format!("http://127.0.0.1:{port}/jsonrpc"))
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("aria2c RPC error ({method}): {e}"))?;

        let val: Value = resp
            .json()
            .await
            .map_err(|e| format!("aria2c invalid JSON ({method}): {e}"))?;

        if let Some(err) = val.get("error") {
            let msg = err
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown aria2c error");
            return Err(format!("aria2c: {msg}"));
        }
        Ok(val.get("result").cloned().unwrap_or(Value::Null))
    }

    pub async fn add_uri(
        &self,
        url: &str,
        bearer_token: &str,
        dir: &str,
        file_name: &str,
        split: usize,
        start_paused: bool,
    ) -> Result<String, String> {
        self.ready().await?;
        let s = split.clamp(1, 8).to_string();
        let options = json!({
            "dir": dir,
            "out": file_name,
            "continue": "true",
            "split": s,
            "max-connection-per-server": s,
            "header": [format!("Authorization: Bearer {bearer_token}")],
            "pause": if start_paused { "true" } else { "false" },
        });
        let res = self.rpc_call("aria2.addUri", json!([[url], options])).await?;
        res.as_str()
            .map(str::to_string)
            .ok_or_else(|| "aria2c did not return a transfer GID".to_string())
    }

    pub async fn pause(&self, gid: &str) -> Result<(), String> {
        // forcePause aborts active sockets immediately with zero delay
        let _ = self.rpc_call("aria2.forcePause", json!([gid])).await?;
        let _ = self.rpc_call("aria2.saveSession", json!([])).await;
        Ok(())
    }

    pub async fn unpause(&self, gid: &str) -> Result<(), String> {
        let _ = self.rpc_call("aria2.unpause", json!([gid])).await?;
        Ok(())
    }

    pub async fn remove(&self, gid: &str) -> Result<(), String> {
        let _ = self.rpc_call("aria2.forceRemove", json!([gid])).await;
        let _ = self.rpc_call("aria2.removeDownloadResult", json!([gid])).await;
        let _ = self.rpc_call("aria2.saveSession", json!([])).await;
        Ok(())
    }

    pub async fn tell_status(&self, gid: &str) -> Result<Aria2Status, String> {
        let fields = json!([
            "gid",
            "status",
            "totalLength",
            "completedLength",
            "downloadSpeed",
            "connections",
            "errorMessage"
        ]);
        let res = self.rpc_call("aria2.tellStatus", json!([gid, fields])).await?;
        let parse_u64 = |k: &str| {
            res.get(k)
                .and_then(|v| v.as_str())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0)
        };
        Ok(Aria2Status {
            gid: res
                .get("gid")
                .and_then(|v| v.as_str())
                .unwrap_or(gid)
                .to_string(),
            status: res
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("error")
                .to_string(),
            total_length: parse_u64("totalLength"),
            completed_length: parse_u64("completedLength"),
            download_speed: parse_u64("downloadSpeed"),
            connections: parse_u64("connections") as usize,
            error_message: res
                .get("errorMessage")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string),
        })
    }

    pub fn shutdown(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(mut d) = guard.take() {
                let _ = d.child.kill();
                let _ = d.child.wait();
            }
        }
    }
}

impl Drop for Aria2Daemon {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn pick_free_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Could not bind local RPC port: {e}"))?;
    Ok(listener
        .local_addr()
        .map_err(|e| format!("Could not read local RPC port: {e}"))?
        .port())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn aria2_sidecar_downloads_pauses_resumes_exact_bytes() {
        if Aria2Daemon::find_binary().is_none() {
            eprintln!("Skipping aria2 live test: binary not fetched");
            return;
        }
        use axum::{body::Body, extract::Request, http::{header, StatusCode}, response::Response, routing::get, Router};

        let payload: Vec<u8> = (0u8..=250).cycle().take(512 * 1024).collect();
        let expected_hash = blake3::hash(&payload).to_hex().to_string();
        let payload_arc = std::sync::Arc::new(payload);

        let app = Router::new().route(
            "/test.bin",
            get({
                let data = payload_arc.clone();
                move |req: Request| {
                    let data = data.clone();
                    async move {
                        let total = data.len() as u64;
                        if let Some(range) = req.headers().get(header::RANGE).and_then(|v| v.to_str().ok()) {
                            if let Ok((s, e)) = crate::media::parse_byte_range(range, total) {
                                let slice = data[s as usize..=e as usize].to_vec();
                                return Response::builder()
                                    .status(StatusCode::PARTIAL_CONTENT)
                                    .header(header::ACCEPT_RANGES, "bytes")
                                    .header(header::CONTENT_RANGE, format!("bytes {s}-{e}/{total}"))
                                    .header(header::CONTENT_LENGTH, slice.len())
                                    .body(Body::from(slice))
                                    .unwrap();
                            }
                        }
                        Response::builder()
                            .status(StatusCode::OK)
                            .header(header::ACCEPT_RANGES, "bytes")
                            .header(header::CONTENT_LENGTH, total)
                            .body(Body::from((*data).clone()))
                            .unwrap()
                    }
                }
            }),
        );

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let tmp = std::env::temp_dir().join(format!("muxy_aria2_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let daemon = Aria2Daemon::new(&tmp.join("state"));
        let gid = daemon
            .add_uri(
                &format!("http://127.0.0.1:{port}/test.bin"),
                "tok",
                &tmp.to_string_lossy(),
                "out.bin",
                2,
                true,
            )
            .await
            .expect("aria2 addUri should succeed");

        let st_paused = daemon.tell_status(&gid).await.unwrap();
        assert_eq!(st_paused.status, "paused");

        daemon.unpause(&gid).await.unwrap();

        let mut completed = false;
        for _ in 0..50 {
            let st = daemon.tell_status(&gid).await.unwrap();
            if st.status == "complete" {
                completed = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(completed, "aria2 download should complete");
        let actual_hash = blake3::hash(&std::fs::read(tmp.join("out.bin")).unwrap())
            .to_hex()
            .to_string();
        assert_eq!(actual_hash, expected_hash);

        daemon.shutdown();
        server.abort();
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
