//! Prompt text for drafting, and parsing of what comes back. Port of `prompts.py`.

use std::sync::LazyLock;

use regex::Regex;

use super::DraftError;
use super::diff_pack::Packed;

static FENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)^```[a-zA-Z]*\n(.*?)\n?```$").unwrap());
static TITLE_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(#+\s*|title:\s*)").unwrap());

fn style(subjects: &[String]) -> String {
    if subjects.is_empty() {
        return "Use conventional commits (feat:, fix:, docs:, refactor:, test:, chore:).".into();
    }
    let list: Vec<String> = subjects.iter().take(20).map(|s| format!("- {s}")).collect();
    format!("Match the style of the recent commit subjects of this repository:\n{}", list.join("\n"))
}

fn note(diff: &Packed) -> &'static str {
    if diff.truncated { "\nThe diff was shortened; do not guess about the parts you cannot see.\n" } else { "" }
}

pub fn commit_prompt(diff: &Packed, subjects: &[String]) -> String {
    format!(
        "Write a git commit message for the changes below.\n\
         Rules: subject line in the imperative mood, at most 72 characters; then, only if useful, a blank line and a short \
         body that says why. Do not mention AI or assistants. Output the message only, no quotes, no code fences.\n\
         {}\n{}\n--- DIFF START ---\n{}\n--- DIFF END ---\n",
        style(subjects), note(diff), diff.text)
}

pub fn pr_prompt(diff: &Packed, commits: &[String], subjects: &[String]) -> String {
    let listed = if commits.is_empty() { "(no commits listed)".to_string() } else { commits.iter().map(|c| format!("- {c}")).collect::<Vec<_>>().join("\n") };
    format!(
        "Write a pull request title and description for the branch below.\n\
         Output format: first line is the title (at most 72 characters, no prefix like 'Title:'); then a blank line; then a \
         markdown body with a '## Summary' section (bullets) and a '## Test plan' section (bullets). \
         Do not mention AI or assistants. No code fences around the whole answer.\n\
         {}\n{}\nCommits on this branch:\n{}\n\n--- DIFF START ---\n{}\n--- DIFF END ---\n",
        style(subjects), note(diff), listed, diff.text)
}

fn clean(raw: &str) -> String {
    let text = raw.trim();
    FENCE.captures(text).map(|m| m[1].trim().to_string()).unwrap_or_else(|| text.to_string())
}

pub fn parse_commit(raw: &str) -> Result<String, DraftError> {
    let mut text = clean(raw);
    let quoted = text.chars().count() > 1 && matches!((text.chars().next(), text.chars().last()), (Some(a), Some(b)) if a == b && (a == '"' || a == '\''));
    if quoted {
        text = text[1..text.len() - 1].trim().to_string();
    }
    if text.is_empty() { Err(DraftError::new("empty", "The model returned no message")) } else { Ok(text) }
}

pub fn parse_pr(raw: &str) -> Result<(String, String), DraftError> {
    let text = clean(raw);
    let mut lines = text.lines().skip_while(|l| l.trim().is_empty());
    let Some(first) = lines.next() else { return Err(DraftError::new("empty", "The model returned no text")) };
    let title = TITLE_PREFIX.replace(first.trim(), "").trim_matches(['`', '"', '\'', ' ']).to_string();
    Ok((title, lines.collect::<Vec<_>>().join("\n").trim().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diff(text: &str, truncated: bool) -> Packed {
        Packed { text: text.into(), truncated, omitted: vec![] }
    }

    #[test]
    fn commit_prompt_carries_diff_and_repo_style() {
        let t = commit_prompt(&diff("DIFFBODY", false), &["fix: a".into(), "feat: b".into()]);
        assert!(t.contains("DIFFBODY") && t.contains("- fix: a") && t.contains("72"));
    }

    #[test]
    fn commit_prompt_defaults_to_conventional_commits_and_warns_when_cut() {
        let t = commit_prompt(&diff("d", true), &[]);
        assert!(t.contains("conventional commits") && t.contains("shortened"));
    }

    #[test]
    fn pr_prompt_lists_commits() {
        let t = pr_prompt(&diff("D", false), &["feat: x".into()], &[]);
        assert!(t.contains("- feat: x") && t.contains("## Test plan"));
    }

    #[test]
    fn parse_commit_strips_fences_and_quotes() {
        assert_eq!(parse_commit("```\nfix: a bug\n\nwhy\n```").unwrap(), "fix: a bug\n\nwhy");
        assert_eq!(parse_commit("\"fix: a bug\"\n").unwrap(), "fix: a bug");
        assert_eq!(parse_commit("  \n").unwrap_err().kind, "empty");
    }

    #[test]
    fn parse_pr_splits_title_and_body() {
        let (title, body) = parse_pr("Title: Add drafts\n\n## Summary\n- x\n").unwrap();
        assert_eq!(title, "Add drafts");
        assert!(body.starts_with("## Summary"));
        assert_eq!(parse_pr("# Only title").unwrap().0, "Only title");
        assert_eq!(parse_pr("").unwrap_err().kind, "empty");
    }
}
