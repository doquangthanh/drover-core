//! Mail between the coordinator and the workers, questions, and decision gates. Part of `Engine`.

use std::collections::HashMap;

use super::engine::{Engine, Res, err, new_id};
use super::model::*;

const GROUPS: [&str; 8] = ["all", "idle", "claude", "codex", "opencode", "droid", "grok", "cursor"];
const ALL_ROWS: usize = 100;

#[derive(Debug, Clone, PartialEq)]
pub enum Address { Run(String), Dispatch(String), Group(String) }

pub fn parse_address(addr: &str) -> Res<Address> {
    if let Some(id) = addr.strip_prefix("run:").filter(|i| !i.is_empty()) {
        return Ok(Address::Run(id.into()));
    }
    if let Some(id) = addr.strip_prefix("dispatch:").filter(|i| !i.is_empty()) {
        return Ok(Address::Dispatch(id.into()));
    }
    if let Some(g) = addr.strip_prefix('@') && (GROUPS.contains(&g) || g.strip_prefix("worktree:").is_some_and(|w| !w.is_empty())) {
        return Ok(Address::Group(g.into()));
    }
    err("bad_params", format!("unknown address {addr:?}: use run:<id>, dispatch:<id> or a group like @all"))
}

#[derive(Clone)]
pub struct NewMessage {
    /// Needed for a group message from a sender that is no dispatch.
    pub run: Option<String>,
    pub from: String,
    pub to: String,
    pub kind: MsgKind,
    pub subject: String,
    pub body: String,
    pub task_id: Option<String>,
    pub dispatch_id: Option<String>,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CheckMode {
    /// The oldest unread message, marked handled.
    Consume,
    /// The oldest unread message, left unread.
    Peek,
    /// The newest 100 messages, left as they are.
    All,
}

impl Engine {
    pub fn send(&mut self, m: NewMessage, now: f64) -> Res<String> {
        if m.kind == MsgKind::WorkerDone {
            return err("bad_params", "a worker_done report goes through worker_done (it needs the task and dispatch ids)");
        }
        let run = match parse_address(&m.to)? {
            Address::Run(id) => self.run(&id)?.id.clone(),
            Address::Dispatch(id) => self.dispatch(&id)?.run.clone(),
            Address::Group(_) => return err("bad_params", "a group message goes through send_group (it needs the workers' states)"),
        };
        if let Some(given) = &m.run && *given != run {
            return err("bad_params", "run does not match the address");
        }
        let id = new_id("msg");
        self.push_message(Message {
            id: id.clone(), run, from: m.from, to: m.to, kind: m.kind, subject: m.subject, body: m.body, task_id: m.task_id,
            dispatch_id: m.dispatch_id, outcome: None, files: vec![], options: m.options, resolution: None, at: now, handled: false,
        });
        Ok(id)
    }

    /// The active workers of `run` a group reaches, never the sender and never the coordinator. `states`: pane id -> state.
    /// `all`; `idle` (waiting at their prompt: idle or done); an agent name (`claude`, `codex`...); `worktree:<path or folder name>`.
    pub fn group_targets(&self, run: &str, group: &str, sender: Option<&str>, states: &HashMap<String, String>) -> Vec<String> {
        let wt = group.strip_prefix("worktree:");
        self.state.dispatches.iter()
            .filter(|d| d.run == run && d.status == DispatchStatus::Active && Some(d.id.as_str()) != sender)
            .filter(|d| match group {
                "all" => true,
                "idle" => d.pane.as_ref().and_then(|p| states.get(p)).is_some_and(|s| s == "idle" || s == "done"),
                _ => match wt {
                    Some(w) => d.worktree.as_deref().is_some_and(|x| x == w || x.rsplit('/').next() == Some(w)),
                    None => d.agent == group,
                },
            })
            .map(|d| d.id.clone()).collect()
    }

    /// One message in each target worker's inbox (`dispatch:<id>`); returns their ids (empty when nobody matches).
    pub fn send_group(&mut self, m: NewMessage, states: &HashMap<String, String>, now: f64) -> Res<Vec<String>> {
        if m.kind == MsgKind::WorkerDone {
            return err("bad_params", "a worker_done report is never sent to a group");
        }
        let Address::Group(group) = parse_address(&m.to)? else { return err("bad_params", "not a group address") };
        let sender = m.from.strip_prefix("dispatch:").map(String::from);
        let run = match &sender {
            Some(d) => self.dispatch(d)?.run.clone(),
            None => match &m.run {
                Some(r) => self.run(r)?.id.clone(),
                None => return err("no_run", "a sender in no run cannot message a group"),
            },
        };
        let mut ids = vec![];
        for target in self.group_targets(&run, &group, sender.as_deref(), states) {
            ids.push(self.send(NewMessage { to: format!("dispatch:{target}"), run: Some(run.clone()), ..m.clone() }, now)?);
        }
        Ok(ids)
    }

    pub fn unread(&self, addr: &str) -> usize {
        self.state.messages.iter().filter(|m| m.to == addr && !m.handled).count()
    }

    /// Read the inbox of `run:<id>` or `dispatch:<id>`.
    pub fn check(&mut self, addr: &str, mode: CheckMode) -> Res<Vec<Message>> {
        match parse_address(addr)? {
            Address::Run(id) => { self.run(&id)?; }
            Address::Dispatch(id) => { self.dispatch(&id)?; }
            Address::Group(_) => return err("bad_params", "a group has no inbox"),
        }
        let mine: Vec<usize> = self.state.messages.iter().enumerate().filter(|(_, m)| m.to == addr).map(|(i, _)| i).collect();
        let first_unread = mine.iter().copied().find(|i| !self.state.messages[*i].handled);
        Ok(match (mode, first_unread) {
            (CheckMode::All, _) => mine[mine.len().saturating_sub(ALL_ROWS)..].iter().map(|i| self.state.messages[*i].clone()).collect(),
            (_, None) => vec![],
            (CheckMode::Peek, Some(i)) => vec![self.state.messages[i].clone()],
            (CheckMode::Consume, Some(i)) => {
                self.state.messages[i].handled = true;
                vec![self.state.messages[i].clone()]
            }
        })
    }

    /// Mark one message handled (for a delivery that `check` showed without taking it).
    pub fn ack(&mut self, id: &str) -> Res<()> {
        let ix = self.state.messages.iter().position(|m| m.id == id).map_or_else(|| err("not_found", format!("no message {id}")), Ok)?;
        self.state.messages[ix].handled = true;
        Ok(())
    }

    /// A worker's question to its coordinator; returns the message id (the answer comes back as mail to the dispatch).
    pub fn ask(&mut self, dispatch_id: &str, question: &str, options: Vec<String>, now: f64) -> Res<String> {
        if question.trim().is_empty() {
            return err("bad_params", "a question needs text");
        }
        let d = self.dispatch(dispatch_id)?;
        if d.status != DispatchStatus::Active {
            return err("wrong_state", "only an active worker can ask");
        }
        let (run, task) = (d.run.clone(), d.task.clone());
        self.send(NewMessage {
            run: Some(run.clone()), from: format!("dispatch:{dispatch_id}"), to: format!("run:{run}"), kind: MsgKind::Question,
            subject: format!("{task} asks"), body: question.trim().to_string(), task_id: Some(task), dispatch_id: Some(dispatch_id.into()), options,
        }, now)
    }

    /// Answer a question. The first answer is kept: the same again is fine, a different one fails.
    pub fn answer(&mut self, question_id: &str, answer: &str, now: f64) -> Res<()> {
        let qix = self.state.messages.iter().position(|m| m.id == question_id && m.kind == MsgKind::Question)
            .map_or_else(|| err("not_found", format!("no question {question_id}")), Ok)?;
        if let Some(prev) = &self.state.messages[qix].resolution {
            return if prev == answer { Ok(()) } else { err("answer_conflict", "the question was already answered differently") };
        }
        let (run, dispatch) = (self.state.messages[qix].run.clone(), self.state.messages[qix].dispatch_id.clone().unwrap_or_default());
        self.state.messages[qix].resolution = Some(answer.to_string());
        self.state.messages[qix].handled = true;
        self.send(NewMessage {
            run: Some(run.clone()), from: format!("run:{run}"), to: format!("dispatch:{dispatch}"), kind: MsgKind::Answer,
            subject: "answer".into(), body: answer.to_string(), task_id: None, dispatch_id: Some(dispatch), options: vec![],
        }, now)?;
        Ok(())
    }

    /// Block a task until a decision is recorded.
    pub fn gate_create(&mut self, task: &str, question: &str, options: Vec<String>, now: f64) -> Res<String> {
        let tix = self.task_ix(task)?;
        if question.trim().is_empty() {
            return err("bad_params", "a gate needs a question");
        }
        if !matches!(self.state.tasks[tix].status, TaskStatus::Pending | TaskStatus::Ready | TaskStatus::Blocked) {
            return err("wrong_state", "a gate can only block a task that has not started");
        }
        self.state.tasks[tix].status = TaskStatus::Blocked;
        let id = new_id("gate");
        let run = self.state.tasks[tix].run.clone();
        self.state.gates.push(Gate { id: id.clone(), run, task: task.to_string(), question: question.trim().to_string(), options, resolution: None, created_at: now });
        Ok(id)
    }

    /// Record the decision (the first one is kept). The task is released when none of its gates is open.
    pub fn gate_resolve(&mut self, id: &str, resolution: &str) -> Res<()> {
        let gix = self.state.gates.iter().position(|g| g.id == id).map_or_else(|| err("not_found", format!("no gate {id}")), Ok)?;
        if let Some(prev) = &self.state.gates[gix].resolution {
            return if prev == resolution { Ok(()) } else { err("answer_conflict", "the gate was already resolved differently") };
        }
        let g = &self.state.gates[gix];
        if !g.options.is_empty() && !g.options.iter().any(|o| o == resolution) {
            return err("bad_params", format!("the resolution must be one of: {}", g.options.join(", ")));
        }
        let (task, run) = (g.task.clone(), g.run.clone());
        self.state.gates[gix].resolution = Some(resolution.to_string());
        if !self.state.gates.iter().any(|g| g.task == task && g.resolution.is_none()) {
            let tix = self.task_ix(&task)?;
            if self.state.tasks[tix].status == TaskStatus::Blocked {
                self.state.tasks[tix].status = TaskStatus::Pending;
                self.refresh_ready(&run);
            }
        }
        Ok(())
    }
}
