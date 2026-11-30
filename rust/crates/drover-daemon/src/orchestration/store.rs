//! `orchestration.json` in the state folder: loaded once at start, written whole after a change.

use std::path::{Path, PathBuf};

use super::model::State;

pub fn file_path() -> PathBuf {
    crate::paths::state_dir().join("orchestration.json")
}

/// The saved state; missing -> empty. A file that cannot be read is kept as `<name>.bak` and the state starts empty.
pub fn load(path: &Path) -> State {
    let Ok(text) = std::fs::read_to_string(path) else { return State::default() };
    match serde_json::from_str::<State>(&text) {
        Ok(state) => state,
        Err(e) => {
            let bak = path.with_extension("json.bak");
            let kept = std::fs::copy(path, &bak).is_ok();
            crate::log::warn(&format!("ignoring unreadable {} ({e}); copy kept: {kept}", path.display()));
            State::default()
        }
    }
}

/// Write to a temporary file and rename it over `path`, so a crash never leaves half a file.
pub fn save(path: &Path, state: &State) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(state).map_err(std::io::Error::other)?)?;
    crate::paths::restrict_to_owner(&tmp);
    std::fs::rename(&tmp, path)
}
