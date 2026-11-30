//! Rules of the engine, table-driven where it helps. No daemon, no processes.

use serde_json::json;

use super::engine::*;
use super::mail::*;
use super::model::*;
use super::store;

fn engine() -> (Engine, String) {
    let mut e = Engine::new(State::default());
    let run = e.run_create("ship promo codes", Some("%1".into()), 1.0).unwrap();
    (e, run)
}

fn task(e: &mut Engine, run: &str, title: &str, deps: &[&str]) -> String {
    let deps: Vec<String> = deps.iter().map(|d| d.to_string()).collect();
    e.task_create(run, title, "", &deps, 2.0).unwrap()
}

fn start(e: &mut Engine, task: &str) -> String {
    e.dispatch_start(DispatchReq { task: task.into(), agent: "claude".into(), model: None, effort: None, worktree: None, pane: Some("%9".into()), keep_open: false, retry_of: None }, 3.0).unwrap()
}

fn done(task: &str, dispatch: &str, outcome: Outcome) -> WorkerDone {
    WorkerDone { task_id: task.into(), dispatch_id: dispatch.into(), outcome, subject: "done".into(), body: "all good".into(), files: vec!["a.rs".into()] }
}

fn status(e: &Engine, task: &str) -> TaskStatus {
    e.task(task).unwrap().status
}

fn kind<T: std::fmt::Debug>(r: Res<T>) -> &'static str {
    r.unwrap_err().kind
}

#[test]
fn runs_have_a_current_one_and_resolve_it() {
    let (mut e, run) = engine();
    assert_eq!(e.resolve_run(None).unwrap(), run);
    let second = e.run_create("another", None, 5.0).unwrap();
    assert_eq!(e.resolve_run(None).unwrap(), second); // the newest
    assert_eq!(e.resolve_run(Some(&run)).unwrap(), run);
    e.run_use(&run).unwrap();
    assert_eq!(e.resolve_run(None).unwrap(), run);
    assert_eq!(kind(e.run_create("  ", None, 1.0)), "bad_params");
    assert_eq!(kind(e.resolve_run(Some("run_nope"))), "not_found");
    assert_eq!(kind(Engine::new(State::default()).resolve_run(None)), "no_run");
}

#[test]
fn a_diamond_becomes_ready_as_its_dependencies_complete() {
    let (mut e, run) = engine();
    let (a, b) = (task(&mut e, &run, "a", &[]), task(&mut e, &run, "b", &[]));
    let c = task(&mut e, &run, "c", &[&a, &b]);
    assert_eq!((status(&e, &a), status(&e, &b), status(&e, &c)), (TaskStatus::Ready, TaskStatus::Ready, TaskStatus::Pending));
    let da = start(&mut e, &a);
    e.worker_done(done(&a, &da, Outcome::Succeeded), 4.0).unwrap();
    assert_eq!(status(&e, &c), TaskStatus::Pending); // b is not done yet
    let db = start(&mut e, &b);
    e.worker_done(done(&b, &db, Outcome::Succeeded), 5.0).unwrap();
    assert_eq!(status(&e, &c), TaskStatus::Ready);
    assert_eq!(e.task_list(&run, true).iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["c"]);
}

#[test]
fn tasks_need_text_and_existing_dependencies_of_the_same_run() {
    let (mut e, run) = engine();
    assert_eq!(kind(e.task_create(&run, " ", "", &[], 1.0)), "bad_params");
    assert_eq!(kind(e.task_create(&run, "x", "", &["task_nope".into()], 1.0)), "not_found");
    let other = e.run_create("other", None, 2.0).unwrap();
    let foreign = task(&mut e, &other, "foreign", &[]);
    assert_eq!(kind(e.task_create(&run, "x", "", &[foreign], 1.0)), "bad_params");
    let t = e.task_create(&run, "", "Add the endpoint\nwith tests", &[], 1.0).unwrap();
    assert_eq!(e.task(&t).unwrap().title, "Add the endpoint"); // the title comes from the spec
    let dup = e.task_create(&run, "d", "", &[t.clone(), t.clone()], 1.0).unwrap();
    assert_eq!(e.task(&dup).unwrap().deps, [t]);
}

#[test]
fn a_report_completes_the_task_once_and_mails_the_coordinator() {
    let (mut e, run) = engine();
    let (a, b) = (task(&mut e, &run, "a", &[]), task(&mut e, &run, "b", &[]));
    let d = start(&mut e, &a);
    assert_eq!(status(&e, &a), TaskStatus::Dispatched);
    assert_eq!(kind(e.worker_done(done(&b, &d, Outcome::Succeeded), 4.0)), "stale_dispatch"); // another task's id
    e.worker_done(done(&a, &d, Outcome::Succeeded), 4.0).unwrap();
    assert_eq!(status(&e, &a), TaskStatus::Completed);
    assert_eq!(e.task(&a).unwrap().result.as_ref().unwrap()["outcome"], "succeeded");
    assert_eq!(kind(e.worker_done(done(&a, &d, Outcome::Succeeded), 5.0)), "stale_dispatch"); // reported twice
    let mail = e.check(&format!("run:{run}"), CheckMode::Consume).unwrap();
    assert_eq!((mail.len(), mail[0].kind, mail[0].outcome.as_deref(), mail[0].files.clone()), (1, MsgKind::WorkerDone, Some("succeeded"), vec!["a.rs".to_string()]));
}

#[test]
fn dispatching_needs_a_ready_task_an_active_run_and_an_agent() {
    let (mut e, run) = engine();
    let a = task(&mut e, &run, "a", &[]);
    let b = task(&mut e, &run, "b", &[&a]);
    let req = |t: &str| DispatchReq { task: t.into(), agent: "claude".into(), model: Some("m".into()), effort: None, worktree: None, pane: None, keep_open: true, retry_of: None };
    assert_eq!(kind(e.dispatch_start(req(&b), 1.0)), "wrong_state"); // pending
    assert_eq!(kind(e.dispatch_start(DispatchReq { agent: " ".into(), ..req(&a) }, 1.0)), "bad_params");
    let d = e.dispatch_start(req(&a), 1.0).unwrap();
    assert_eq!((e.dispatch(&d).unwrap().attempt, e.dispatch(&d).unwrap().keep_open), (1, true));
    assert_eq!(kind(e.dispatch_start(req(&a), 1.0)), "wrong_state"); // already dispatched
    e.dispatch_attach_pane(&d, "%4").unwrap();
    assert_eq!(e.dispatch(&d).unwrap().pane.as_deref(), Some("%4"));
    e.run_set_status(&run, RunStatus::Cancelled).unwrap();
    e.worker_done(done(&a, &d, Outcome::Succeeded), 2.0).unwrap();
    assert_eq!(kind(e.dispatch_start(req(&b), 3.0)), "wrong_state"); // run not active
}

#[test]
fn a_failed_report_fails_the_task_and_a_retry_needs_retry_of() {
    let (mut e, run) = engine();
    let a = task(&mut e, &run, "a", &[]);
    let d1 = start(&mut e, &a);
    e.worker_done(done(&a, &d1, Outcome::Failed), 4.0).unwrap();
    assert_eq!(status(&e, &a), TaskStatus::Failed);
    let plain = DispatchReq { task: a.clone(), agent: "claude".into(), model: None, effort: None, worktree: None, pane: None, keep_open: false, retry_of: None };
    assert_eq!(kind(e.dispatch_start(plain, 5.0)), "wrong_state");
    let retry = DispatchReq { task: a.clone(), agent: "codex".into(), model: None, effort: None, worktree: None, pane: None, keep_open: false, retry_of: Some(d1.clone()) };
    let d2 = e.dispatch_start(retry, 5.0).unwrap();
    assert_eq!((e.dispatch(&d2).unwrap().attempt, status(&e, &a)), (2, TaskStatus::Dispatched));
    let bad = DispatchReq { task: a.clone(), agent: "claude".into(), model: None, effort: None, worktree: None, pane: None, keep_open: false, retry_of: Some(d2) };
    assert_eq!(kind(e.dispatch_start(bad, 6.0)), "wrong_state"); // task is dispatched now
}

#[test]
fn a_worker_that_exits_silently_is_retried_until_the_breaker_trips() {
    let (mut e, run) = engine();
    let a = task(&mut e, &run, "a", &[]);
    for attempt in 1..=2 {
        let d = start(&mut e, &a);
        assert_eq!(e.dispatch_exited(&d, 4.0).unwrap(), ExitOutcome::Retry, "attempt {attempt}");
        assert_eq!(status(&e, &a), TaskStatus::Ready);
        assert_eq!(e.dispatch_exited(&d, 5.0).unwrap(), ExitOutcome::Settled); // a second exit event changes nothing
    }
    let d = start(&mut e, &a);
    assert_eq!(e.dispatch_exited(&d, 6.0).unwrap(), ExitOutcome::Failed);
    assert_eq!(status(&e, &a), TaskStatus::Failed);
    let notes: Vec<String> = e.check(&format!("run:{run}"), CheckMode::All).unwrap().into_iter().map(|m| m.body).collect();
    assert_eq!(notes.len(), 3);
    assert!(notes[0].contains("ready for attempt 2 of 3") && notes[2].contains("failed after 3 attempts"));
    let retry = DispatchReq { task: a.clone(), agent: "claude".into(), model: None, effort: None, worktree: None, pane: None, keep_open: false, retry_of: Some(d) };
    assert_eq!(kind(e.dispatch_start(retry, 7.0)), "circuit_open");
}

#[test]
fn stop_abandon_release_and_keep_open() {
    let (mut e, run) = engine();
    let (a, b) = (task(&mut e, &run, "a", &[]), task(&mut e, &run, "b", &[]));
    let da = start(&mut e, &a);
    assert_eq!(kind(e.dispatch_release(&da)), "wrong_state"); // still active
    assert_eq!(e.dispatch_stop(&da, false, 4.0).unwrap(), ExitOutcome::Retry);
    assert_eq!(e.dispatch(&da).unwrap().status, DispatchStatus::Stopped);
    assert_eq!(kind(e.dispatch_stop(&da, false, 5.0)), "wrong_state");
    e.dispatch_release(&da).unwrap();
    assert!(e.dispatch(&da).unwrap().released);
    let db = start(&mut e, &b);
    e.dispatch_stop(&db, true, 6.0).unwrap();
    assert_eq!(e.dispatch(&db).unwrap().status, DispatchStatus::Abandoned);
    e.dispatch_keep_open(&db, true).unwrap();
    assert!(e.dispatch(&db).unwrap().keep_open);
}

#[test]
fn task_update_blocks_and_unblocks() {
    let (mut e, run) = engine();
    let a = task(&mut e, &run, "a", &[]);
    let b = task(&mut e, &run, "b", &[&a]);
    e.task_update(&a, Some(TaskStatus::Blocked), Some(json!({"reason": "waiting on credentials"}))).unwrap();
    assert_eq!(status(&e, &a), TaskStatus::Blocked);
    assert_eq!(e.task(&a).unwrap().result.as_ref().unwrap()["reason"], "waiting on credentials");
    e.task_update(&a, Some(TaskStatus::Ready), None).unwrap();
    assert_eq!(status(&e, &a), TaskStatus::Ready);
    e.task_update(&b, Some(TaskStatus::Blocked), None).unwrap();
    e.task_update(&b, Some(TaskStatus::Ready), None).unwrap();
    assert_eq!(status(&e, &b), TaskStatus::Pending); // its dependency is not done
    assert_eq!(kind(e.task_update(&a, Some(TaskStatus::Completed), None)), "bad_params");
}

#[test]
fn gates_block_a_task_and_keep_the_first_decision() {
    let (mut e, run) = engine();
    let a = task(&mut e, &run, "a", &[]);
    let g = e.gate_create(&a, "Merge it?", vec!["yes".into(), "no".into()], 2.0).unwrap();
    assert_eq!(status(&e, &a), TaskStatus::Blocked);
    assert_eq!(kind(e.task_update(&a, Some(TaskStatus::Ready), None)), "wrong_state"); // gate still open
    assert_eq!(kind(e.gate_resolve(&g, "maybe")), "bad_params");
    e.gate_resolve(&g, "yes").unwrap();
    assert_eq!(status(&e, &a), TaskStatus::Ready);
    e.gate_resolve(&g, "yes").unwrap(); // the same again is fine
    assert_eq!(kind(e.gate_resolve(&g, "no")), "answer_conflict");
    let g1 = e.gate_create(&a, "One?", vec![], 3.0).unwrap();
    let g2 = e.gate_create(&a, "Two?", vec![], 3.0).unwrap();
    e.gate_resolve(&g1, "x").unwrap();
    assert_eq!(status(&e, &a), TaskStatus::Blocked); // g2 is still open
    e.gate_resolve(&g2, "y").unwrap();
    assert_eq!(status(&e, &a), TaskStatus::Ready);
    let d = start(&mut e, &a);
    assert_eq!(kind(e.gate_create(&a, "Late?", vec![], 4.0)), "wrong_state");
    assert!(e.dispatch(&d).is_ok());
}

#[test]
fn addresses_are_parsed_and_checked() {
    assert_eq!(parse_address("run:run_1").unwrap(), Address::Run("run_1".into()));
    assert_eq!(parse_address("dispatch:d").unwrap(), Address::Dispatch("d".into()));
    assert_eq!(parse_address("@idle").unwrap(), Address::Group("idle".into()));
    assert_eq!(parse_address("@worktree:w1").unwrap(), Address::Group("worktree:w1".into()));
    for bad in ["", "run:", "@", "@nobody", "@worktree:", "pane:%1", "all"] {
        assert_eq!(kind(parse_address(bad)), "bad_params", "{bad:?}");
    }
}

fn say(e: &mut Engine, run: &str, to: &str, subject: &str) -> Res<String> {
    e.send(NewMessage { run: Some(run.into()), from: "run:x".into(), to: to.into(), kind: MsgKind::Status, subject: subject.into(), body: String::new(), task_id: None, dispatch_id: None, options: vec![] }, 9.0)
}

#[test]
fn mail_is_fifo_and_check_modes_differ() {
    let (mut e, run) = engine();
    let inbox = format!("run:{run}");
    for s in ["first", "second", "third"] {
        say(&mut e, &run, &inbox, s).unwrap();
    }
    assert_eq!(e.unread(&inbox), 3);
    assert_eq!(e.check(&inbox, CheckMode::Peek).unwrap()[0].subject, "first");
    assert_eq!(e.check(&inbox, CheckMode::Peek).unwrap()[0].subject, "first"); // peek does not consume
    assert_eq!(e.check(&inbox, CheckMode::All).unwrap().len(), 3);
    assert_eq!(e.check(&inbox, CheckMode::Consume).unwrap()[0].subject, "first");
    assert_eq!(e.check(&inbox, CheckMode::Consume).unwrap()[0].subject, "second");
    let third = e.check(&inbox, CheckMode::Peek).unwrap();
    e.ack(&third[0].id).unwrap();
    assert!(e.check(&inbox, CheckMode::Consume).unwrap().is_empty());
    assert_eq!(e.check(&inbox, CheckMode::All).unwrap().len(), 3); // handled mail is still listed by All
    assert_eq!(kind(e.ack("msg_nope")), "not_found");
    assert_eq!(kind(e.check("@all", CheckMode::Consume)), "bad_params");
}

#[test]
fn sending_validates_the_address_the_kind_and_the_run() {
    let (mut e, run) = engine();
    let d = {
        let a = task(&mut e, &run, "a", &[]);
        start(&mut e, &a)
    };
    assert_eq!(kind(say(&mut e, &run, "dispatch:nope", "x")), "not_found");
    assert_eq!(kind(say(&mut e, &run, "nonsense", "x")), "bad_params");
    assert!(say(&mut e, &run, &format!("dispatch:{d}"), "hello worker").is_ok());
    assert_eq!(e.unread(&format!("dispatch:{d}")), 1);
    let report = NewMessage { run: None, from: format!("dispatch:{d}"), to: format!("run:{run}"), kind: MsgKind::WorkerDone, subject: String::new(), body: String::new(), task_id: None, dispatch_id: None, options: vec![] };
    assert_eq!(kind(e.send(report, 9.0)), "bad_params");
    let other = e.run_create("other", None, 5.0).unwrap();
    assert_eq!(kind(say(&mut e, &other, &format!("run:{run}"), "x")), "bad_params"); // --run must match the audience
    let group = NewMessage { run: None, from: format!("dispatch:{d}"), to: "@idle".into(), kind: MsgKind::Status, subject: String::new(), body: String::new(), task_id: None, dispatch_id: None, options: vec![] };
    assert_eq!(kind(e.send(group, 9.0)), "bad_params"); // groups go through send_group
}

#[test]
fn a_question_is_answered_once_and_the_answer_reaches_the_worker() {
    let (mut e, run) = engine();
    let a = task(&mut e, &run, "a", &[]);
    let d = start(&mut e, &a);
    assert_eq!(kind(e.ask(&d, " ", vec![], 5.0)), "bad_params");
    let q = e.ask(&d, "Shared component or only this page?", vec!["shared".into(), "page-only".into()], 5.0).unwrap();
    let asked = e.check(&format!("run:{run}"), CheckMode::Consume).unwrap();
    assert_eq!((asked[0].kind, asked[0].options.len()), (MsgKind::Question, 2));
    e.answer(&q, "page-only", 6.0).unwrap();
    e.answer(&q, "page-only", 7.0).unwrap(); // same answer again
    assert_eq!(kind(e.answer(&q, "shared", 8.0)), "answer_conflict");
    let reply = e.check(&format!("dispatch:{d}"), CheckMode::Consume).unwrap();
    assert_eq!((reply[0].kind, reply[0].body.as_str()), (MsgKind::Answer, "page-only"));
    assert_eq!(kind(e.answer("msg_nope", "x", 9.0)), "not_found");
    e.worker_done(done(&a, &d, Outcome::Succeeded), 10.0).unwrap();
    assert_eq!(kind(e.ask(&d, "Late?", vec![], 11.0)), "wrong_state"); // settled workers cannot ask
}

#[test]
fn reset_is_refused_while_a_worker_runs() {
    let (mut e, run) = engine();
    let a = task(&mut e, &run, "a", &[]);
    let d = start(&mut e, &a);
    say(&mut e, &run, &format!("run:{run}"), "hi").unwrap();
    assert_eq!(kind(e.reset(ResetScope::Tasks, false)), "busy");
    e.reset(ResetScope::Messages, true).unwrap();
    assert!(e.state.messages.is_empty() && !e.state.tasks.is_empty());
    e.dispatch_stop(&d, false, 5.0).unwrap();
    e.reset(ResetScope::Tasks, false).unwrap();
    assert!(e.state.tasks.is_empty() && e.state.dispatches.is_empty() && e.state.runs.len() == 1);
    e.reset(ResetScope::All, false).unwrap();
    assert_eq!(e.state, State::default());
}

#[test]
fn old_mail_is_trimmed_per_run_handled_first() {
    let (mut e, run) = engine();
    let inbox = format!("run:{run}");
    for i in 0..(MAX_MESSAGES_PER_RUN + 5) {
        say(&mut e, &run, &inbox, &format!("m{i}")).unwrap();
        if i == 0 {
            e.check(&inbox, CheckMode::Consume).unwrap(); // m0 is handled: it goes first
        }
    }
    let all = e.state.messages.iter().filter(|m| m.run == run).count();
    assert_eq!(all, MAX_MESSAGES_PER_RUN);
    // m0 was handled so it went first; the 4 extra messages after that cost the 4 oldest unread ones (m1..m4).
    assert!(e.state.messages.iter().all(|m| !["m0", "m1", "m2", "m3", "m4"].contains(&m.subject.as_str())));
    assert_eq!(e.state.messages.first().unwrap().subject, "m5");
    assert_eq!(e.state.messages.last().unwrap().subject, format!("m{}", MAX_MESSAGES_PER_RUN + 4));
}

#[test]
fn the_snapshot_counts_tasks_and_unread_mail() {
    let (mut e, run) = engine();
    let (a, _b) = (task(&mut e, &run, "a", &[]), task(&mut e, &run, "b", &[]));
    let d = start(&mut e, &a);
    e.worker_done(done(&a, &d, Outcome::Succeeded), 4.0).unwrap();
    e.gate_create(&e.task_list(&run, true)[0].id.clone(), "ok?", vec![], 5.0).unwrap();
    let snap = e.snapshot();
    assert_eq!(snap["runs"][0]["counts"], json!({"blocked": 1, "completed": 1}));
    assert_eq!(snap["runs"][0]["unread"], 1);
    assert_eq!(snap["gates"].as_array().unwrap().len(), 1);
    assert_eq!(snap["current_run"], run.as_str());
}

fn temp_file(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("drover-orch-test-{}", crate::chat::new_id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn the_state_survives_a_save_and_a_load_and_unknown_fields_are_ignored() {
    let path = temp_file("orchestration.json");
    assert_eq!(store::load(&path), State::default()); // missing file
    let (mut e, run) = engine();
    let a = task(&mut e, &run, "a", &[]);
    start(&mut e, &a);
    store::save(&path, &e.state).unwrap();
    assert_eq!(store::load(&path), e.state);
    let mut value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    value["from_a_newer_drover"] = json!(true);
    value["runs"][0]["new_field"] = json!(1);
    std::fs::write(&path, value.to_string()).unwrap();
    assert_eq!(store::load(&path), e.state);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn an_unreadable_file_is_kept_as_bak_and_the_state_starts_empty() {
    let path = temp_file("orchestration.json");
    std::fs::write(&path, "{ not json").unwrap();
    assert_eq!(store::load(&path), State::default());
    assert_eq!(std::fs::read_to_string(path.with_extension("json.bak")).unwrap(), "{ not json");
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn a_start_that_failed_is_taken_back_without_costing_an_attempt() {
    let (mut e, run) = engine();
    let a = task(&mut e, &run, "a", &[]);
    let d = start(&mut e, &a);
    assert_eq!((e.task(&a).unwrap().attempts, status(&e, &a)), (1, TaskStatus::Dispatched));
    e.dispatch_unstart(&d).unwrap();
    assert_eq!((e.task(&a).unwrap().attempts, status(&e, &a), e.state.dispatches.len()), (0, TaskStatus::Ready, 0));
    assert_eq!(kind(e.dispatch_unstart(&d)), "not_found");
    let d2 = start(&mut e, &a);
    e.worker_done(done(&a, &d2, Outcome::Succeeded), 5.0).unwrap();
    assert_eq!(kind(e.dispatch_unstart(&d2)), "wrong_state"); // settled
}

#[test]
fn active_dispatches_are_found_by_pane_and_the_coordinator_is_set() {
    let (mut e, run) = engine();
    let a = task(&mut e, &run, "a", &[]);
    let d = start(&mut e, &a); // started on pane %9
    assert_eq!(e.active_dispatches().len(), 1);
    assert_eq!(e.dispatch_of_pane("%9").unwrap().id, d);
    assert!(e.dispatch_of_pane("%1").is_none());
    e.dispatch_set_worktree(&d, "/tmp/wt").unwrap();
    assert_eq!(e.dispatch(&d).unwrap().worktree.as_deref(), Some("/tmp/wt"));
    e.worker_done(done(&a, &d, Outcome::Succeeded), 5.0).unwrap();
    assert!(e.dispatch_of_pane("%9").is_none() && e.active_dispatches().is_empty());
    e.run_set_coordinator(&run, Some("%2".into())).unwrap();
    assert_eq!(e.run(&run).unwrap().coordinator.as_deref(), Some("%2"));
}

fn states(pairs: &[(&str, &str)]) -> std::collections::HashMap<String, String> {
    pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

/// Three active workers in one run: claude on %1 (worktree /w/api), codex on %2 (/w/web), claude on %3 (no worktree).
fn crew() -> (Engine, String, Vec<String>) {
    let (mut e, run) = engine();
    let mut ids = vec![];
    for (i, (agent, pane, wt)) in [("claude", "%1", Some("/w/api")), ("codex", "%2", Some("/w/web")), ("claude", "%3", None)].into_iter().enumerate() {
        let t = task(&mut e, &run, &format!("t{i}"), &[]);
        let d = e.dispatch_start(DispatchReq { task: t, agent: agent.into(), model: None, effort: None, worktree: wt.map(String::from), pane: Some(pane.into()), keep_open: false, retry_of: None }, 3.0).unwrap();
        ids.push(d);
    }
    (e, run, ids)
}

#[test]
fn groups_pick_workers_by_agent_state_and_worktree_and_skip_the_sender() {
    let (e, run, d) = crew();
    let st = states(&[("%1", "working"), ("%2", "idle"), ("%3", "done")]);
    let targets = |g: &str, sender: Option<&str>| e.group_targets(&run, g, sender, &st);
    assert_eq!(targets("all", None), d);
    assert_eq!(targets("all", Some(&d[0])), [d[1].clone(), d[2].clone()]); // not the sender
    assert_eq!(targets("idle", None), [d[1].clone(), d[2].clone()]); // idle and done wait at their prompt
    assert_eq!(targets("claude", None), [d[0].clone(), d[2].clone()]);
    assert_eq!(targets("codex", None), [d[1].clone()]);
    assert_eq!(targets("worktree:/w/api", None), [d[0].clone()]);
    assert_eq!(targets("worktree:web", None), [d[1].clone()]); // by folder name too
    assert!(targets("opencode", None).is_empty() && targets("worktree:nope", None).is_empty());
}

#[test]
fn a_settled_worker_is_not_in_any_group() {
    let (mut e, run, d) = crew();
    let t = e.dispatch(&d[0]).unwrap().task.clone();
    e.worker_done(done(&t, &d[0], Outcome::Succeeded), 5.0).unwrap();
    assert_eq!(e.group_targets(&run, "all", None, &states(&[])), [d[1].clone(), d[2].clone()]);
}

#[test]
fn a_group_message_lands_in_each_target_inbox_and_never_in_the_coordinators() {
    let (mut e, run, d) = crew();
    let st = states(&[("%1", "working"), ("%2", "idle"), ("%3", "idle")]);
    let msg = |from: &str, to: &str| NewMessage { run: Some(run.clone()), from: from.into(), to: to.into(), kind: MsgKind::Status, subject: "heads up".into(), body: "pausing".into(), task_id: None, dispatch_id: None, options: vec![] };
    let sent = e.send_group(msg(&format!("run:{run}"), "@idle"), &st, 9.0).unwrap();
    assert_eq!(sent.len(), 2);
    assert_eq!((e.unread(&format!("dispatch:{}", d[0])), e.unread(&format!("dispatch:{}", d[1])), e.unread(&format!("dispatch:{}", d[2]))), (0, 1, 1));
    assert_eq!(e.unread(&format!("run:{run}")), 0);
    let got = e.check(&format!("dispatch:{}", d[1]), CheckMode::Consume).unwrap();
    assert_eq!((got[0].subject.as_str(), got[0].body.as_str(), got[0].to.as_str()), ("heads up", "pausing", format!("dispatch:{}", d[1]).as_str()));
    // A worker sending to @all reaches the others, not itself.
    let sent = e.send_group(msg(&format!("dispatch:{}", d[0]), "@all"), &st, 10.0).unwrap();
    assert_eq!(sent.len(), 2);
    assert_eq!(e.unread(&format!("dispatch:{}", d[0])), 0);
    assert!(e.send_group(msg(&format!("run:{run}"), "@opencode"), &st, 11.0).unwrap().is_empty());
}

#[test]
fn group_messages_are_checked() {
    let (mut e, run, _d) = crew();
    let st = states(&[]);
    let base = NewMessage { run: Some(run.clone()), from: format!("run:{run}"), to: "@all".into(), kind: MsgKind::Status, subject: String::new(), body: String::new(), task_id: None, dispatch_id: None, options: vec![] };
    assert_eq!(kind(e.send_group(NewMessage { kind: MsgKind::WorkerDone, ..base.clone() }, &st, 9.0)), "bad_params");
    assert_eq!(kind(e.send_group(NewMessage { to: format!("run:{run}"), ..base.clone() }, &st, 9.0)), "bad_params");
    assert_eq!(kind(e.send_group(NewMessage { run: None, ..base.clone() }, &st, 9.0)), "no_run");
    assert_eq!(kind(e.send_group(NewMessage { to: "@nobody".into(), ..base }, &st, 9.0)), "bad_params");
}
