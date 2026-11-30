//! The text a worker starts with, and the command line that starts it.

use drover_core::launch_command::split_command;

/// Agents that take their first prompt as an argument (`claude "..."`, `codex "..."`).
pub const AGENTS: [&str; 2] = ["claude", "codex"];

/// The contract plus the task, as the worker's first prompt.
pub fn worker_prompt(task_id: &str, title: &str, dispatch_id: &str, spec: &str) -> String {
    format!(
        "You are a worker in an orchestrated run. Your task is {task_id} (\"{title}\"), dispatch {dispatch_id}.\n\
         Work only in this folder.\n\n\
         When you are done, report exactly once, even if you failed:\n\
         \x20 dr orchestration send --type worker_done --outcome succeeded|failed --subject \"<short>\" --body \"<what you did, what you found, what remains>\" [--files-modified a,b]\n\
         Finished work is `succeeded` even when the results are bad (list the problems in the body); `failed` only means you could not finish.\n\n\
         Do not stop to ask here. Ask your coordinator instead, then end your turn:\n\
         \x20 dr orchestration ask --question \"<question>\" [--options a,b]\n\n\
         When a line like <dr wake ... check=\"...\"> appears, run the check command it names and handle every message it prints.\n\n\
         Your task:\n{}\n",
        if spec.trim().is_empty() { title } else { spec.trim() }
    )
}

/// The first prompt of a coordinator started from the UI: the objective and how to run it.
pub fn coordinator_prompt(run_id: &str, objective: &str, worker_agent: &str, worktree: &str, repo: &str) -> String {
    format!(
        "You are the coordinator of an orchestrated run ({run_id}).\n\
         Objective: {}\n\n\
         First run `dr skill` and follow its Orchestration section. Break the objective into tasks with `dr orchestration task-create` \
         (use --deps for the order they must happen in). Start a worker for every task that is ready:\n\
         \x20 dr orchestration worker-start --task <task id> --agent {worker_agent} --worktree {worktree} --repo {}\n\
         then end your turn. You are woken when a worker reports, asks or waits at a prompt: run the check command named in the wake line \
         and handle every message, then start the tasks that became ready. When every task is completed, run `dr orchestration run-stop` \
         and tell the user what was done. Do not edit files yourself; workers do the work.\n",
        objective.trim(), quote(repo)
    )
}

/// POSIX single quotes: the form `split_command` and the login shell both read back as one word.
fn quote_posix(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// What `split_command` reads as one word on Windows: it knows `"..."` and `'...'` and no escapes, so pick the quote the
/// text does not contain. A text with both loses its apostrophes (they become typographic ones): the double quotes of the
/// commands in a worker's contract must stay as they are.
pub(crate) fn quote_windows(s: &str) -> String {
    if !s.contains('\'') {
        format!("'{s}'")
    } else if !s.contains('"') {
        format!("\"{s}\"")
    } else {
        format!("'{}'", s.replace('\'', "\u{2019}"))
    }
}

fn quote(s: &str) -> String {
    if cfg!(windows) { quote_windows(s) } else { quote_posix(s) }
}

/// `claude --model m '<prompt>'`. `agent` and `model` must already be checked with `plain_word`.
pub fn worker_command(agent: &str, model: Option<&str>, prompt: &str) -> String {
    match model {
        Some(m) => format!("{agent} --model {m} {}", quote(prompt)),
        None => format!("{agent} {}", quote(prompt)),
    }
}

/// An agent id or model name that is safe to put on a command line: letters, digits and `. _ - : /`.
pub fn plain_word(s: &str) -> bool {
    !s.is_empty() && s.len() <= 80 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '/'))
}

/// The pane name for a worker: the task title as a short slug.
pub fn pane_slug(title: &str) -> String {
    let slug: String = title.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let slug = slug.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    let slug: String = slug.chars().take(24).collect();
    if slug.is_empty() { "worker".into() } else { slug.trim_end_matches('-').to_string() }
}

#[allow(dead_code)]
fn roundtrip(command: &str) -> Option<Vec<String>> {
    split_command(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prompt_names_the_ids_the_commands_and_the_task() {
        let p = worker_prompt("task_1", "Add endpoint", "disp_9", "Add POST /promo.\nWith tests.");
        for needle in ["task_1", "Add endpoint", "disp_9", "dr orchestration send --type worker_done", "dr orchestration ask", "Add POST /promo.\nWith tests."] {
            assert!(p.contains(needle), "{needle}");
        }
        assert!(worker_prompt("t", "Only a title", "d", "  ").ends_with("Only a title\n"));
    }

    #[test]
    fn the_coordinator_prompt_names_the_run_the_objective_and_the_worker_settings() {
        let p = coordinator_prompt("run_1", "  Add promo codes ", "codex", "new-child", "/work/my repo");
        for needle in ["run_1", "Objective: Add promo codes", "dr skill", "--agent codex", "--worktree new-child", "--repo '/work/my repo'", "dr orchestration run-stop"] {
            assert!(p.contains(needle), "{needle}");
        }
    }

    #[test]
    fn the_command_reads_back_as_the_agent_and_one_prompt_word() {
        // No double quote here: on Windows the text is wrapped in one, and both platforms then read it back unchanged.
        let prompt = "It's a test\nwith $VARS, `ticks`, and a 'single' quote";
        for (model, expect) in [(None, 2), (Some("opus"), 4)] {
            let words = roundtrip(&worker_command("claude", model, prompt)).unwrap();
            assert_eq!(words.len(), expect);
            assert_eq!(words.last().unwrap(), prompt);
            assert_eq!(words[0], "claude");
        }
    }

    #[test]
    fn a_contract_with_double_quotes_survives_on_this_platform() {
        let prompt = worker_prompt("task_1", "Add endpoint", "disp_9", "Add POST /promo.");
        let words = roundtrip(&worker_command("claude", None, &prompt)).unwrap();
        assert_eq!(words.len(), 2);
        assert_eq!(words[1], prompt); // double quotes, backticks and newlines intact
    }

    #[test]
    fn windows_quoting_picks_the_quote_the_text_does_not_contain() {
        use drover_core::launch_command::split_windows;
        let one = |s: &str| { let w = split_windows(&format!("claude {}", quote_windows(s))); assert_eq!(w.len(), 2, "{s:?}"); w[1].clone() };
        assert_eq!(one("plain \"double\" quotes\nand a line"), "plain \"double\" quotes\nand a line"); // wrapped in single quotes
        assert_eq!(one("it's fine"), "it's fine"); // wrapped in double quotes
        assert_eq!(one("it's \"both\""), "it\u{2019}s \"both\""); // apostrophes become typographic, nothing else changes
        assert_eq!(one("$VAR `x` 100%"), "$VAR `x` 100%");
    }

    #[test]
    fn only_plain_words_are_accepted_for_agents_and_models() {
        for ok in ["claude", "codex", "claude-opus-4.1", "anthropic/model:v2"] {
            assert!(plain_word(ok), "{ok}");
        }
        for bad in ["", "rm -rf", "a;b", "a b", "$(x)", "a'b", "x\n", &"a".repeat(81)] {
            assert!(!plain_word(bad), "{bad:?}");
        }
    }

    #[test]
    fn pane_slugs_are_short_and_never_empty() {
        assert_eq!(pane_slug("POST /promo endpoint"), "post-promo-endpoint");
        assert_eq!(pane_slug("!!!"), "worker");
        assert!(pane_slug(&"word ".repeat(20)).len() <= 24);
    }
}
