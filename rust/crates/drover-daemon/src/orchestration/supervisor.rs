//! Watches the workers once per status tick: a worker pane that exited without reporting, a worker stuck on a
//! permission prompt (mail to the coordinator), and mail waiting for an agent (a line typed into its prompt, with the
//! same safety rules as helper notes: only an idle agent, never a half-typed message).

use std::sync::Arc;

use drover_core::pane_session::PaneSession;

use super::mail::NewMessage;
use super::model::{MsgKind, RunStatus};
use crate::ctx::Ctx;
use crate::manager::Manager;

pub fn enabled(ctx: &Ctx) -> bool {
    ctx.settings.lock().unwrap().bool("orchestration.enabled", false)
}

struct Watch {
    dispatch: String,
    task: String,
    run: String,
    pane: Option<String>,
    unread: usize,
}

struct RunWatch {
    run: String,
    coordinator: Option<String>,
    unread: usize,
}

/// The line typed into an agent that has mail. `kind` is `run` or `dispatch`.
pub fn wake_text(kind: &str, id: &str, unread: usize) -> String {
    let s = if unread == 1 { "" } else { "s" };
    format!("<dr wake {kind}=\"{id}\" unread=\"{unread}\" check=\"dr orchestration check --{kind} {id}\">{unread} new message{s} for you; run the check command</dr>")
}

/// The last lines on a worker's screen: what the prompt it waits at says.
pub fn prompt_excerpt(lines: &[String]) -> String {
    let shown: Vec<String> = lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).map(|l| l.chars().take(200).collect()).collect();
    shown[shown.len().saturating_sub(8)..].join("\n")
}

fn screen_excerpt(pane: &PaneSession) -> String {
    prompt_excerpt(&pane.state.lock().unwrap().screen.visible_lines())
}

/// Called from the status monitor with the manager locked.
pub fn tick(ctx: &Arc<Ctx>, m: &mut Manager, now: f64) {
    if !enabled(ctx) {
        return;
    }
    let (watches, runs) = ctx.orch.read(|e| {
        let w: Vec<Watch> = e.active_dispatches().into_iter().map(|d| Watch {
            dispatch: d.id.clone(), task: d.task.clone(), run: d.run.clone(), pane: d.pane.clone(), unread: e.unread(&format!("dispatch:{}", d.id)),
        }).collect();
        let r: Vec<RunWatch> = e.state.runs.iter().filter(|r| r.status == RunStatus::Active).map(|r| RunWatch {
            run: r.id.clone(), coordinator: r.coordinator.clone(), unread: e.unread(&format!("run:{}", r.id)),
        }).collect();
        (w, r)
    });
    for w in &watches {
        let Some(pane_id) = &w.pane else { continue };
        let pane = m.panes.get(pane_id).filter(|p| p.alive()).cloned();
        let Some(pane) = pane else {
            let _ = ctx.orch.mutate(|e| e.dispatch_exited(&w.dispatch, now));
            ctx.orch.runtime.lock().unwrap().escalated.remove(&w.dispatch);
            continue;
        };
        let blocked = pane.state_name() == "blocked";
        let first_time = {
            let mut rt = ctx.orch.runtime.lock().unwrap();
            if blocked { rt.escalated.insert(w.dispatch.clone()) } else { rt.escalated.remove(&w.dispatch); false }
        };
        if first_time {
            let body = screen_excerpt(&pane);
            let _ = ctx.orch.mutate(|e| e.send(NewMessage {
                run: Some(w.run.clone()), from: format!("dispatch:{}", w.dispatch), to: format!("run:{}", w.run), kind: MsgKind::Escalation,
                subject: format!("{} is waiting at a permission prompt", w.task), body, task_id: Some(w.task.clone()),
                dispatch_id: Some(w.dispatch.clone()), options: vec![],
            }, now));
        }
        wake(ctx, m, &format!("dispatch:{}", w.dispatch), "dispatch", &w.dispatch, Some(pane_id), w.unread);
    }
    for r in &runs {
        let coordinator = r.coordinator.as_ref().filter(|c| m.panes.get(*c).is_some_and(|p| p.alive()));
        wake(ctx, m, &format!("run:{}", r.run), "run", &r.run, coordinator, r.unread);
    }
}

/// Queue one wake-up line when an inbox has more unread mail than its owner was told about.
fn wake(ctx: &Ctx, m: &mut Manager, inbox: &str, kind: &str, id: &str, pane: Option<&String>, unread: usize) {
    let mut rt = ctx.orch.runtime.lock().unwrap();
    let told = rt.woken.get(inbox).copied().unwrap_or(0);
    if unread == 0 {
        rt.woken.remove(inbox);
    } else if unread > told {
        if let Some(pane) = pane {
            m.notes.add_text(pane, &format!("orch:{inbox}"), &wake_text(kind, id, unread));
            rt.woken.insert(inbox.to_string(), unread);
        }
    } else if unread < told {
        rt.woken.insert(inbox.to_string(), unread);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wake_line_names_the_inbox_the_count_and_the_check_command() {
        assert_eq!(wake_text("run", "run_1", 1), "<dr wake run=\"run_1\" unread=\"1\" check=\"dr orchestration check --run run_1\">1 new message for you; run the check command</dr>");
        assert!(wake_text("dispatch", "disp_2", 3).contains("3 new messages") && wake_text("dispatch", "disp_2", 3).contains("--dispatch disp_2"));
    }

    #[test]
    fn the_prompt_excerpt_keeps_the_last_non_empty_lines_trimmed() {
        let lines: Vec<String> = (0..20).map(|i| if i % 5 == 0 { String::new() } else { format!("  line {i}  ") }).collect();
        let got = prompt_excerpt(&lines);
        assert_eq!(got.lines().count(), 8);
        assert!(got.ends_with("line 19") && !got.contains("  line"));
        assert_eq!(prompt_excerpt(&["  ".into()]), "");
        assert!(prompt_excerpt(&["x".repeat(500)]).chars().count() == 200);
    }
}
