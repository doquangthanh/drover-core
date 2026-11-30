//! The data of an orchestration: plain structs that go to `orchestration.json` and to the UIs.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RunStatus { Active, Done, Cancelled }

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TaskStatus { Pending, Ready, Dispatched, Completed, Failed, Blocked }

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DispatchStatus { Active, Succeeded, Failed, Stopped, Abandoned }

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MsgKind { Status, Dispatch, WorkerDone, Escalation, Question, Answer, Heartbeat }

impl MsgKind {
    pub fn parse(s: &str) -> Option<MsgKind> {
        Some(match s {
            "status" => MsgKind::Status, "dispatch" => MsgKind::Dispatch, "worker_done" => MsgKind::WorkerDone,
            "escalation" => MsgKind::Escalation, "question" => MsgKind::Question, "answer" => MsgKind::Answer,
            "heartbeat" => MsgKind::Heartbeat, _ => return None,
        })
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Run {
    pub id: String,
    pub objective: String,
    pub status: RunStatus,
    /// The coordinator's pane, once known.
    #[serde(default)]
    pub coordinator: Option<String>,
    pub created_at: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Task {
    pub id: String,
    pub run: String,
    pub title: String,
    #[serde(default)]
    pub spec: String,
    #[serde(default)]
    pub deps: Vec<String>,
    pub status: TaskStatus,
    /// What the last worker reported: {outcome, summary, files}, or what `task-update` set.
    #[serde(default)]
    pub result: Option<Value>,
    #[serde(default)]
    pub attempts: u32,
    pub created_at: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Dispatch {
    pub id: String,
    pub task: String,
    pub run: String,
    pub attempt: u32,
    #[serde(default)]
    pub pane: Option<String>,
    #[serde(default)]
    pub worktree: Option<String>,
    pub agent: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub effort: Option<String>,
    pub status: DispatchStatus,
    #[serde(default)]
    pub keep_open: bool,
    /// The worker's terminal was cleaned up after the dispatch settled.
    #[serde(default)]
    pub released: bool,
    pub started_at: f64,
    #[serde(default)]
    pub ended_at: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Message {
    pub id: String,
    pub run: String,
    /// `run:<id>` or `dispatch:<id>`.
    pub from: String,
    /// `run:<id>`, `dispatch:<id>` or a group (`@all`, `@idle`, `@claude`, ...).
    pub to: String,
    pub kind: MsgKind,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub task_id: Option<String>,
    #[serde(default)]
    pub dispatch_id: Option<String>,
    #[serde(default)]
    pub outcome: Option<String>,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub options: Vec<String>,
    /// The answer to a question (the first one is kept).
    #[serde(default)]
    pub resolution: Option<String>,
    pub at: f64,
    /// `check` took it.
    #[serde(default)]
    pub handled: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Gate {
    pub id: String,
    pub run: String,
    pub task: String,
    pub question: String,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub resolution: Option<String>,
    pub created_at: f64,
}

/// Everything saved in `orchestration.json`. Unknown fields are ignored so a newer file still loads.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct State {
    #[serde(default)]
    pub runs: Vec<Run>,
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub dispatches: Vec<Dispatch>,
    #[serde(default)]
    pub messages: Vec<Message>,
    #[serde(default)]
    pub gates: Vec<Gate>,
    /// The Run commands use when none is named: the newest, or the one picked with `run-use`.
    #[serde(default)]
    pub current_run: Option<String>,
}
