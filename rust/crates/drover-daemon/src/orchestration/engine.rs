//! The rules of Runs, Tasks and Dispatches. No I/O: callers pass `now`, and save the state after a change.
//!
//! Task: `pending` (a dependency is not completed) -> `ready` -> `dispatched` (one active Dispatch) -> `completed` or
//! `failed`; `blocked` by an open gate or `task-update`. A Dispatch is one attempt; only its id may settle the task
//! (a stale id is refused). A worker that exits without reporting fails its Dispatch and the task goes back to `ready`,
//! until `max_attempts` attempts have failed (the circuit breaker) and the task fails.

use std::collections::{BTreeMap, HashSet};

use serde_json::{Value, json};

use super::model::*;

pub const MAX_ATTEMPTS: u32 = 3;
pub const MAX_MESSAGES_PER_RUN: usize = 1000;

#[derive(Debug, Clone, PartialEq)]
pub struct EngineError {
    /// not_found | bad_params | wrong_state | stale_dispatch | circuit_open | answer_conflict | busy | no_run
    pub kind: &'static str,
    pub message: String,
}

pub type Res<T> = Result<T, EngineError>;

pub fn err<T>(kind: &'static str, message: impl Into<String>) -> Res<T> {
    Err(EngineError { kind, message: message.into() })
}

pub fn new_id(prefix: &str) -> String {
    format!("{prefix}_{}", crate::chat::new_id())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome { Succeeded, Failed }

impl Outcome {
    pub fn parse(s: &str) -> Res<Outcome> {
        match s {
            "succeeded" => Ok(Outcome::Succeeded),
            "failed" => Ok(Outcome::Failed),
            other => err("bad_params", format!("outcome must be succeeded or failed, not {other:?}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExitOutcome { Settled, Retry, Failed }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResetScope { Tasks, Messages, All }

pub struct DispatchReq {
    pub task: String,
    pub agent: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub worktree: Option<String>,
    pub pane: Option<String>,
    pub keep_open: bool,
    /// An earlier, settled Dispatch of the same task: lets a `failed` task be tried again.
    pub retry_of: Option<String>,
}

pub struct WorkerDone {
    pub task_id: String,
    pub dispatch_id: String,
    pub outcome: Outcome,
    pub subject: String,
    pub body: String,
    pub files: Vec<String>,
}

pub struct Engine {
    pub state: State,
    pub max_attempts: u32,
}

impl Engine {
    pub fn new(state: State) -> Self {
        Engine { state, max_attempts: MAX_ATTEMPTS }
    }

    pub(super) fn run_ix(&self, id: &str) -> Res<usize> {
        self.state.runs.iter().position(|r| r.id == id).map_or_else(|| err("not_found", format!("no run {id}")), Ok)
    }
    pub(super) fn task_ix(&self, id: &str) -> Res<usize> {
        self.state.tasks.iter().position(|t| t.id == id).map_or_else(|| err("not_found", format!("no task {id}")), Ok)
    }
    pub(super) fn dispatch_ix(&self, id: &str) -> Res<usize> {
        self.state.dispatches.iter().position(|d| d.id == id).map_or_else(|| err("not_found", format!("no dispatch {id}")), Ok)
    }
    pub fn run(&self, id: &str) -> Res<&Run> { Ok(&self.state.runs[self.run_ix(id)?]) }
    pub fn task(&self, id: &str) -> Res<&Task> { Ok(&self.state.tasks[self.task_ix(id)?]) }
    pub fn dispatch(&self, id: &str) -> Res<&Dispatch> { Ok(&self.state.dispatches[self.dispatch_ix(id)?]) }

    /// The named Run, else the current one.
    pub fn resolve_run(&self, run: Option<&str>) -> Res<String> {
        match run.or(self.state.current_run.as_deref()) {
            Some(id) => self.run(id).map(|r| r.id.clone()),
            None => err("no_run", "no run yet: create one with run-create"),
        }
    }

    pub fn run_create(&mut self, objective: &str, coordinator: Option<String>, now: f64) -> Res<String> {
        if objective.trim().is_empty() {
            return err("bad_params", "a run needs an objective");
        }
        let id = new_id("run");
        self.state.runs.push(Run { id: id.clone(), objective: objective.trim().to_string(), status: RunStatus::Active, coordinator, created_at: now });
        self.state.current_run = Some(id.clone());
        Ok(id)
    }

    pub fn run_use(&mut self, id: &str) -> Res<()> {
        self.run_ix(id)?;
        self.state.current_run = Some(id.to_string());
        Ok(())
    }

    pub fn run_set_status(&mut self, id: &str, status: RunStatus) -> Res<()> {
        let ix = self.run_ix(id)?;
        self.state.runs[ix].status = status;
        Ok(())
    }

    pub fn task_create(&mut self, run: &str, title: &str, spec: &str, deps: &[String], now: f64) -> Res<String> {
        self.run_ix(run)?;
        if title.trim().is_empty() && spec.trim().is_empty() {
            return err("bad_params", "a task needs a title or a spec");
        }
        let mut seen = HashSet::new();
        for d in deps {
            if self.task(d)?.run != run {
                return err("bad_params", format!("dependency {d} belongs to another run"));
            }
            seen.insert(d.clone());
        }
        let title = if title.trim().is_empty() { spec.trim().lines().next().unwrap_or("").chars().take(60).collect() } else { title.trim().to_string() };
        let id = new_id("task");
        let mut deps: Vec<String> = deps.iter().filter(|d| seen.remove(*d)).cloned().collect();
        deps.dedup();
        self.state.tasks.push(Task { id: id.clone(), run: run.to_string(), title, spec: spec.trim().to_string(), deps, status: TaskStatus::Pending, result: None, attempts: 0, created_at: now });
        self.refresh_ready(run);
        Ok(id)
    }

    pub fn task_list(&self, run: &str, ready_only: bool) -> Vec<&Task> {
        self.state.tasks.iter().filter(|t| t.run == run && (!ready_only || t.status == TaskStatus::Ready)).collect()
    }

    /// `pending` tasks whose dependencies are all completed become `ready`.
    pub(super) fn refresh_ready(&mut self, run: &str) {
        let done: HashSet<String> = self.state.tasks.iter().filter(|t| t.status == TaskStatus::Completed).map(|t| t.id.clone()).collect();
        for t in self.state.tasks.iter_mut().filter(|t| t.run == run && t.status == TaskStatus::Pending) {
            if t.deps.iter().all(|d| done.contains(d)) {
                t.status = TaskStatus::Ready;
            }
        }
    }

    /// `blocked` (from pending or ready) or `ready` (from blocked, when no gate is open); `result` replaces the stored one.
    pub fn task_update(&mut self, id: &str, status: Option<TaskStatus>, result: Option<Value>) -> Res<()> {
        let ix = self.task_ix(id)?;
        let (cur, run) = (self.state.tasks[ix].status, self.state.tasks[ix].run.clone());
        match status {
            None => {}
            Some(TaskStatus::Blocked) if matches!(cur, TaskStatus::Pending | TaskStatus::Ready) => self.state.tasks[ix].status = TaskStatus::Blocked,
            Some(TaskStatus::Ready) if cur == TaskStatus::Blocked => {
                if self.state.gates.iter().any(|g| g.task == id && g.resolution.is_none()) {
                    return err("wrong_state", "the task has an open gate");
                }
                self.state.tasks[ix].status = TaskStatus::Pending;
                self.refresh_ready(&run);
            }
            Some(other) => return err("bad_params", format!("a {cur:?} task cannot be set to {other:?}").to_lowercase()),
        }
        if result.is_some() {
            self.state.tasks[ix].result = result;
        }
        Ok(())
    }

    pub fn dispatch_start(&mut self, req: DispatchReq, now: f64) -> Res<String> {
        if req.agent.trim().is_empty() {
            return err("bad_params", "a worker needs an agent");
        }
        let tix = self.task_ix(&req.task)?;
        let (run, status, attempts) = (self.state.tasks[tix].run.clone(), self.state.tasks[tix].status, self.state.tasks[tix].attempts);
        if self.run(&run)?.status != RunStatus::Active {
            return err("wrong_state", "the run is not active");
        }
        if !(status == TaskStatus::Ready || (status == TaskStatus::Failed && req.retry_of.is_some())) {
            return err("wrong_state", format!("the task is {status:?}, not ready").to_lowercase());
        }
        if let Some(prev) = &req.retry_of {
            let d = self.dispatch(prev)?;
            if d.task != req.task || d.status == DispatchStatus::Active {
                return err("bad_params", "retry-of must be a settled dispatch of this task");
            }
        }
        if attempts >= self.max_attempts {
            return err("circuit_open", format!("{attempts} attempts already failed"));
        }
        let id = new_id("disp");
        self.state.dispatches.push(Dispatch {
            id: id.clone(), task: req.task, run, attempt: attempts + 1, pane: req.pane, worktree: req.worktree, agent: req.agent,
            model: req.model, effort: req.effort, status: DispatchStatus::Active, keep_open: req.keep_open, released: false,
            started_at: now, ended_at: None,
        });
        self.state.tasks[tix].status = TaskStatus::Dispatched;
        self.state.tasks[tix].attempts = attempts + 1;
        Ok(id)
    }

    pub fn dispatch_attach_pane(&mut self, id: &str, pane: &str) -> Res<()> {
        let ix = self.dispatch_ix(id)?;
        self.state.dispatches[ix].pane = Some(pane.to_string());
        Ok(())
    }

    /// The worker's one report. `succeeded` completes the task, `failed` fails it (no automatic retry). Both ids must match
    /// the active Dispatch, so a late report of an old attempt cannot settle the wrong one.
    pub fn worker_done(&mut self, done: WorkerDone, now: f64) -> Res<()> {
        let dix = self.dispatch_ix(&done.dispatch_id)?;
        if self.state.dispatches[dix].task != done.task_id || self.state.dispatches[dix].status != DispatchStatus::Active {
            return err("stale_dispatch", "this dispatch is not the active one of that task");
        }
        let tix = self.task_ix(&done.task_id)?;
        let run = self.state.tasks[tix].run.clone();
        let ok = done.outcome == Outcome::Succeeded;
        self.state.dispatches[dix].status = if ok { DispatchStatus::Succeeded } else { DispatchStatus::Failed };
        self.state.dispatches[dix].ended_at = Some(now);
        self.state.tasks[tix].status = if ok { TaskStatus::Completed } else { TaskStatus::Failed };
        self.state.tasks[tix].result = Some(json!({"outcome": if ok { "succeeded" } else { "failed" }, "summary": done.body, "files": done.files}));
        self.push_message(Message {
            id: new_id("msg"), run: run.clone(), from: format!("dispatch:{}", done.dispatch_id), to: format!("run:{run}"), kind: MsgKind::WorkerDone,
            subject: done.subject, body: done.body, task_id: Some(done.task_id), dispatch_id: Some(done.dispatch_id),
            outcome: Some(if ok { "succeeded" } else { "failed" }.into()), files: done.files, options: vec![], resolution: None, at: now, handled: false,
        });
        self.refresh_ready(&run);
        Ok(())
    }

    /// The worker pane exited. No report yet: the Dispatch fails and the task is tried again, or fails at the breaker.
    pub fn dispatch_exited(&mut self, id: &str, now: f64) -> Res<ExitOutcome> {
        self.end_without_report(id, DispatchStatus::Failed, "exited without a report", now)
    }

    /// `worker-stop` (or `abandon`, which only fences the assignment): same effect on the task as an exit.
    pub fn dispatch_stop(&mut self, id: &str, abandon: bool, now: f64) -> Res<ExitOutcome> {
        let ix = self.dispatch_ix(id)?;
        if self.state.dispatches[ix].status != DispatchStatus::Active {
            return err("wrong_state", "the dispatch already settled");
        }
        let (status, why) = if abandon { (DispatchStatus::Abandoned, "was abandoned") } else { (DispatchStatus::Stopped, "was stopped") };
        self.end_without_report(id, status, why, now)
    }

    fn end_without_report(&mut self, id: &str, status: DispatchStatus, why: &str, now: f64) -> Res<ExitOutcome> {
        let dix = self.dispatch_ix(id)?;
        if self.state.dispatches[dix].status != DispatchStatus::Active {
            return Ok(ExitOutcome::Settled);
        }
        self.state.dispatches[dix].status = status;
        self.state.dispatches[dix].ended_at = Some(now);
        let (tid, attempt, run) = (self.state.dispatches[dix].task.clone(), self.state.dispatches[dix].attempt, self.state.dispatches[dix].run.clone());
        let tix = self.task_ix(&tid)?;
        let (outcome, text) = if attempt >= self.max_attempts {
            self.state.tasks[tix].status = TaskStatus::Failed;
            (ExitOutcome::Failed, format!("Attempt {attempt} {why}; the task failed after {attempt} attempts."))
        } else {
            self.state.tasks[tix].status = TaskStatus::Ready;
            (ExitOutcome::Retry, format!("Attempt {attempt} {why}; the task is ready for attempt {} of {}.", attempt + 1, self.max_attempts))
        };
        self.push_message(Message {
            id: new_id("msg"), run: run.clone(), from: format!("dispatch:{id}"), to: format!("run:{run}"), kind: MsgKind::Status,
            subject: format!("{tid} attempt {attempt}"), body: text, task_id: Some(tid), dispatch_id: Some(id.to_string()),
            outcome: None, files: vec![], options: vec![], resolution: None, at: now, handled: false,
        });
        Ok(outcome)
    }

    pub fn dispatch_set_worktree(&mut self, id: &str, worktree: &str) -> Res<()> {
        let ix = self.dispatch_ix(id)?;
        self.state.dispatches[ix].worktree = Some(worktree.to_string());
        Ok(())
    }

    /// The worker could not be started after `dispatch_start`: forget that attempt as if it never happened.
    pub fn dispatch_unstart(&mut self, id: &str) -> Res<()> {
        let ix = self.dispatch_ix(id)?;
        if self.state.dispatches[ix].status != DispatchStatus::Active {
            return err("wrong_state", "only an active dispatch can be taken back");
        }
        let d = self.state.dispatches.remove(ix);
        let tix = self.task_ix(&d.task)?;
        self.state.tasks[tix].status = TaskStatus::Ready;
        self.state.tasks[tix].attempts = d.attempt.saturating_sub(1);
        Ok(())
    }

    pub fn active_dispatches(&self) -> Vec<&Dispatch> {
        self.state.dispatches.iter().filter(|d| d.status == DispatchStatus::Active).collect()
    }

    /// The active dispatch running in `pane`, if that pane is a worker.
    pub fn dispatch_of_pane(&self, pane: &str) -> Option<&Dispatch> {
        self.state.dispatches.iter().find(|d| d.status == DispatchStatus::Active && d.pane.as_deref() == Some(pane))
    }

    pub fn run_set_coordinator(&mut self, id: &str, pane: Option<String>) -> Res<()> {
        let ix = self.run_ix(id)?;
        self.state.runs[ix].coordinator = pane;
        Ok(())
    }

    pub fn dispatch_keep_open(&mut self, id: &str, keep: bool) -> Res<()> {
        let ix = self.dispatch_ix(id)?;
        self.state.dispatches[ix].keep_open = keep;
        Ok(())
    }

    /// Clean up the worker's terminal after the dispatch settled (the caller closes the pane).
    pub fn dispatch_release(&mut self, id: &str) -> Res<()> {
        let ix = self.dispatch_ix(id)?;
        if self.state.dispatches[ix].status == DispatchStatus::Active {
            return err("wrong_state", "the dispatch is still active; stop it first");
        }
        self.state.dispatches[ix].released = true;
        Ok(())
    }

    /// Forget tasks (with their dispatches and gates), messages, or everything. Refused while a dispatch is active, unless `force`.
    pub fn reset(&mut self, scope: ResetScope, force: bool) -> Res<()> {
        if !force && self.state.dispatches.iter().any(|d| d.status == DispatchStatus::Active) {
            return err("busy", "a worker is still running; stop it first or use force");
        }
        match scope {
            ResetScope::Tasks => { self.state.tasks.clear(); self.state.dispatches.clear(); self.state.gates.clear(); }
            ResetScope::Messages => self.state.messages.clear(),
            ResetScope::All => self.state = State::default(),
        }
        Ok(())
    }

    /// For the UIs: runs with task counts and unread mail, plus tasks, dispatches and open gates.
    pub fn snapshot(&self) -> Value {
        let runs: Vec<Value> = self.state.runs.iter().map(|r| {
            let mut counts: BTreeMap<String, u32> = BTreeMap::new();
            for t in self.state.tasks.iter().filter(|t| t.run == r.id) {
                *counts.entry(format!("{:?}", t.status).to_lowercase()).or_default() += 1;
            }
            let mut v = serde_json::to_value(r).unwrap_or_default();
            v["counts"] = json!(counts);
            v["unread"] = json!(self.unread(&format!("run:{}", r.id)));
            v
        }).collect();
        let open: Vec<&Gate> = self.state.gates.iter().filter(|g| g.resolution.is_none()).collect();
        json!({"runs": runs, "tasks": self.state.tasks, "dispatches": self.state.dispatches, "gates": open, "current_run": self.state.current_run})
    }

    pub(super) fn push_message(&mut self, m: Message) {
        let run = m.run.clone();
        self.state.messages.push(m);
        // Keep the newest MAX_MESSAGES_PER_RUN of a run: drop the oldest handled mail first, then the oldest.
        while self.state.messages.iter().filter(|x| x.run == run).count() > MAX_MESSAGES_PER_RUN {
            let ix = self.state.messages.iter().position(|x| x.run == run && x.handled).or_else(|| self.state.messages.iter().position(|x| x.run == run));
            if let Some(i) = ix { self.state.messages.remove(i); }
        }
    }
}
