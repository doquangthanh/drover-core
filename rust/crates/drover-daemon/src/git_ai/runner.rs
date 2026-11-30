//! Run the user's own `claude -p` once, with no tools, from an empty folder (so no project notes or hooks add noise).
//! One call per key (the folder) at a time; it can be cancelled. Port of `runner.py`.

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, LazyLock, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::sync::Notify;

use super::DraftError;
use crate::chat::locator::find_claude;

pub const TIMEOUT: Duration = Duration::from_secs(60);
const ARGS: [&str; 8] = ["-p", "--output-format", "text", "--tools", "", "--no-session-persistence", "--disable-slash-commands", "--strict-mcp-config"];

#[derive(Default)]
struct Job {
    cancelled: AtomicBool,
    stop: Notify,
}

static RUNNING: LazyLock<Mutex<HashMap<String, Arc<Job>>>> = LazyLock::new(Default::default);

/// Removes the job and the scratch folder when the call ends, however it ends.
struct Cleanup {
    key: String,
    dir: std::path::PathBuf,
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        RUNNING.lock().unwrap().remove(&self.key);
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

pub fn available() -> bool {
    find_claude().is_some()
}

/// Stop the draft running for `key`; false when none is.
pub fn cancel(key: &str) -> bool {
    let job = RUNNING.lock().unwrap().get(key).cloned();
    match job {
        Some(j) => {
            j.cancelled.store(true, Ordering::SeqCst);
            j.stop.notify_one();
            true
        }
        None => false,
    }
}

pub async fn run_claude(prompt: &str, key: &str, timeout: Duration) -> Result<String, DraftError> {
    let exe = find_claude().ok_or_else(|| DraftError::new("no_claude", "Claude Code was not found on this machine (install it or put `claude` on PATH)"))?;
    run_with(&exe, &ARGS, prompt, key, timeout).await
}

async fn run_with(exe: &Path, args: &[&str], prompt: &str, key: &str, timeout: Duration) -> Result<String, DraftError> {
    let job = Arc::new(Job::default());
    {
        let mut running = RUNNING.lock().unwrap();
        if running.contains_key(key) {
            return Err(DraftError::new("busy", "A draft is already running for this folder"));
        }
        running.insert(key.to_string(), job.clone());
    }
    let dir = std::env::temp_dir().join(format!("drover-gitai-{}", crate::chat::new_id()));
    let _cleanup = Cleanup { key: key.to_string(), dir: dir.clone() };
    std::fs::create_dir_all(&dir).map_err(|e| DraftError::new("failed", e.to_string()))?;
    let mut cmd = tokio::process::Command::new(exe);
    cmd.args(args).current_dir(&dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = cmd.spawn().map_err(|e| DraftError::new("failed", format!("could not start claude: {e}")))?;
    let mut stdin = child.stdin.take().expect("piped stdin");
    let bytes = prompt.as_bytes().to_vec();
    tokio::spawn(async move { stdin.write_all(&bytes).await.ok(); }); // closed when done, so claude sees the end
    // Dropping the wait on timeout or cancel drops the child, which kills it (kill_on_drop).
    let out = tokio::select! {
        r = child.wait_with_output() => r.map_err(|e| DraftError::new("failed", e.to_string()))?,
        _ = tokio::time::sleep(timeout) => return Err(DraftError::new("timeout", format!("Claude did not answer within {} s", timeout.as_secs()))),
        _ = job.stop.notified() => return Err(DraftError::new("cancelled", "Draft cancelled")),
    };
    if job.cancelled.load(Ordering::SeqCst) {
        return Err(DraftError::new("cancelled", "Draft cancelled"));
    }
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let tail: String = err.chars().rev().take(500).collect::<Vec<_>>().into_iter().rev().collect();
        return Err(DraftError::new("failed", if tail.is_empty() { "claude exited with an error".into() } else { tail }));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// A fake claude: `sh -c <script>` (no file is written, so parallel tests cannot hit "text file busy").
    async fn fake(script: &str, key: &str, timeout: Duration) -> Result<String, DraftError> {
        run_with(Path::new("/bin/sh"), &["-c", script], "hello", key, timeout).await
    }

    const SHORT: Duration = Duration::from_secs(5);

    #[tokio::test]
    async fn returns_stdout_and_sends_the_prompt_on_stdin() {
        assert_eq!(fake("printf 'got:'; cat", "k-stdin", SHORT).await.unwrap(), "got:hello");
        assert!(!RUNNING.lock().unwrap().contains_key("k-stdin"));
    }

    #[tokio::test]
    async fn failure_and_timeout_are_reported_and_clean_up() {
        let e = fake("echo boom >&2; exit 3", "k-fail", SHORT).await.unwrap_err();
        assert_eq!((e.kind, e.message.as_str()), ("failed", "boom"));
        let e = fake("sleep 30", "k-slow", Duration::from_millis(300)).await.unwrap_err();
        assert_eq!(e.kind, "timeout");
        assert!(!RUNNING.lock().unwrap().contains_key("k-slow"));
    }

    #[tokio::test]
    async fn a_second_draft_is_busy_and_cancel_stops_the_first() {
        let first = tokio::spawn(async { fake("sleep 30", "k-same", SHORT).await });
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(fake("true", "k-same", SHORT).await.unwrap_err().kind, "busy");
        assert!(cancel("k-same"));
        assert_eq!(first.await.unwrap().unwrap_err().kind, "cancelled");
        assert!(!cancel("k-same"));
    }
}
