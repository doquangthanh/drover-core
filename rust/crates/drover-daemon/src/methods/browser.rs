//! RPC for the web UI's Browser view: open / close a proxy to a dev server on this machine (see `browser_proxy`).

use std::sync::Arc;

use serde_json::{Value, json};

use crate::browser_proxy::{self, target::parse_target};
use crate::ctx::Ctx;
use crate::method;
use crate::rpc::{MethodSpec, RpcResult, bad, need_str};

pub fn methods() -> Vec<MethodSpec> {
    vec![
        method!("browser.open", "Proxy a dev server on this machine for the Browser view (loopback only)", "url", browser_open),
        method!("browser.close", "Stop a browser proxy", "id", browser_close),
        method!("browser.list", "Open browser proxies", "", browser_list),
        method!("browser.save_pick", "Write a Design Mode pick to <state>/picks/ (newest 100 kept)", "text", browser_save_pick),
        method!("browser.picker", "Design Mode picker script (the Electron window injects it itself)", "", browser_picker),
    ]
}

/// `{id, port, secret, target_port, path}`: the UI loads `http://<its host>:<port><path>?__drover_bp=<secret>`.
async fn browser_open(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    let target = parse_target(&need_str(&p, "url")?).map_err(bad)?;
    let mut out = browser_proxy::open(target.port, ctx.port()).await.map_err(bad)?;
    out["path"] = json!(target.path);
    Ok(out)
}

async fn browser_close(_ctx: Arc<Ctx>, p: Value) -> RpcResult {
    Ok(json!({"closed": browser_proxy::close(&need_str(&p, "id")?)}))
}

async fn browser_list(_ctx: Arc<Ctx>, _p: Value) -> RpcResult {
    Ok(browser_proxy::list())
}

/// `{source}`: the same picker the proxy puts into pages, so the Electron window and the daemon always match.
async fn browser_picker(_ctx: Arc<Ctx>, _p: Value) -> RpcResult {
    Ok(json!({"source": browser_proxy::rewrite::PICKER_JS}))
}

const PICKS_KEPT: usize = 100;
const PICK_MAX_BYTES: usize = 256 * 1024;

/// `{path}`: the pick's full text as a Markdown file, so the prompt only needs one line that names it.
async fn browser_save_pick(_ctx: Arc<Ctx>, p: Value) -> RpcResult {
    let text = need_str(&p, "text")?;
    if text.len() > PICK_MAX_BYTES {
        return Err(bad("pick text too long"));
    }
    let dir = crate::paths::state_dir().join("picks");
    save_pick_in(&dir, &text).map(|path| json!({"path": path.to_string_lossy()})).map_err(|e| bad(format!("could not save the pick: {e}")))
}

/// Writes `<ms>-<n>.md` in `dir`, then removes the oldest files past `PICKS_KEPT`.
pub(crate) fn save_pick_in(dir: &std::path::Path, text: &str) -> std::io::Result<std::path::PathBuf> {
    use std::sync::atomic::{AtomicU32, Ordering};
    static SEQ: AtomicU32 = AtomicU32::new(0);
    std::fs::create_dir_all(dir)?;
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let path = dir.join(format!("{ms:015}-{:04}.md", SEQ.fetch_add(1, Ordering::Relaxed) % 10_000));
    std::fs::write(&path, text)?;
    let mut names: Vec<_> = std::fs::read_dir(dir)?.filter_map(|e| e.ok()).map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md")).collect();
    if names.len() > PICKS_KEPT {
        names.sort();
        for old in &names[..names.len() - PICKS_KEPT] {
            let _ = std::fs::remove_file(old);
        }
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_newest_picks() {
        let dir = std::env::temp_dir().join(format!("drover-picks-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut last = None;
        for i in 0..(PICKS_KEPT + 5) {
            last = Some(save_pick_in(&dir, &format!("pick {i}")).unwrap());
        }
        let count = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(count, PICKS_KEPT);
        assert_eq!(std::fs::read_to_string(last.unwrap()).unwrap(), format!("pick {}", PICKS_KEPT + 4));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
