//! The engine behind a lock, saved to `orchestration.json` and announced to the UIs after every change.
//!
//! Lock order: take the manager lock first, then this one (the supervisor does); never lock the manager from inside
//! `mutate`/`read`.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::Value;

use super::engine::{Engine, Res};
use super::store;
use crate::event_hub::EventHub;

/// What the supervisor remembers between ticks (not saved).
#[derive(Default)]
pub struct Runtime {
    /// Dispatches whose current permission prompt was already reported to the coordinator.
    pub escalated: HashSet<String>,
    /// Inbox (`run:<id>` / `dispatch:<id>`) -> how many unread messages the owner was already woken for.
    pub woken: HashMap<String, usize>,
}

pub struct OrchHandle {
    engine: Mutex<Engine>,
    path: PathBuf,
    hub: Arc<EventHub>,
    pub runtime: Mutex<Runtime>,
}

impl OrchHandle {
    pub fn new(path: PathBuf, hub: Arc<EventHub>) -> Self {
        let engine = Engine::new(store::load(&path));
        OrchHandle { engine: Mutex::new(engine), path, hub, runtime: Mutex::default() }
    }

    pub fn read<T>(&self, f: impl FnOnce(&Engine) -> T) -> T {
        f(&self.engine.lock().unwrap())
    }

    /// Run `f`; when it changed the state, save it and emit the `orch` event.
    pub fn mutate<T>(&self, f: impl FnOnce(&mut Engine) -> Res<T>) -> Res<T> {
        let mut e = self.engine.lock().unwrap();
        let before = e.state.clone();
        let result = f(&mut e);
        if e.state != before {
            if let Err(err) = store::save(&self.path, &e.state) {
                crate::log::warn(&format!("could not save {}: {err}", self.path.display()));
            }
            let snapshot = e.snapshot();
            drop(e);
            self.hub.emit("orch", snapshot);
        }
        result
    }

    pub fn snapshot(&self) -> Value {
        self.engine.lock().unwrap().snapshot()
    }
}
