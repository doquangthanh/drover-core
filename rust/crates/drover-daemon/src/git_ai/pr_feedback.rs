//! What a pull request still needs: failing CI checks and unresolved review threads, read with the GitHub CLI.
//! Read-only. Port of `pr_feedback.py`; the parsing is separate so it is tested with canned JSON.

use std::process::Stdio;

use serde_json::{Value, json};

use super::DraftError;

const THREADS_QUERY: &str = "query($owner:String!,$repo:String!,$n:Int!){repository(owner:$owner,name:$repo){pullRequest(number:$n){\
reviewThreads(first:50){nodes{isResolved isOutdated path line originalLine comments(first:1){nodes{author{login} body}}}}}}}";
const MAX_COMMENTS: usize = 30;

fn upper(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_uppercase()
}

/// failing | pending | passing for one entry of `statusCheckRollup` (a check run or a commit status).
pub fn check_state(item: &Value) -> &'static str {
    let state = if item["__typename"] == "StatusContext" {
        upper(item, "state")
    } else if upper(item, "status") != "COMPLETED" {
        return "pending";
    } else {
        upper(item, "conclusion")
    };
    match state.as_str() {
        "FAILURE" | "TIMED_OUT" | "CANCELLED" | "ACTION_REQUIRED" | "STARTUP_FAILURE" | "ERROR" => "failing",
        "SUCCESS" | "NEUTRAL" | "SKIPPED" => "passing",
        _ => "pending",
    }
}

pub fn parse_checks(rollup: &Value) -> Vec<Value> {
    let text = |item: &Value, keys: &[&str]| keys.iter().find_map(|k| item[*k].as_str().filter(|s| !s.is_empty())).unwrap_or("").to_string();
    rollup.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().map(|i| {
        let name = text(i, &["name", "context"]);
        json!({"name": if name.is_empty() { "check".to_string() } else { name }, "state": check_state(i), "link": text(i, &["detailsUrl", "targetUrl"])})
    }).collect()
}

/// Unresolved review threads as {path, line, author, body, outdated}.
pub fn parse_threads(data: &Value) -> Vec<Value> {
    let nodes = data["data"]["repository"]["pullRequest"]["reviewThreads"]["nodes"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    nodes.iter().filter(|t| t["isResolved"] != true).map(|t| {
        let first = &t["comments"]["nodes"][0];
        let line = t["line"].as_i64().filter(|l| *l != 0).or_else(|| t["originalLine"].as_i64()).unwrap_or(0);
        json!({"path": t["path"].as_str().unwrap_or(""), "line": line, "author": first["author"]["login"].as_str().unwrap_or(""),
               "body": first["body"].as_str().unwrap_or("").trim(), "outdated": t["isOutdated"] == true})
    }).take(MAX_COMMENTS).collect()
}

async fn gh(path: &str, args: &[&str]) -> Result<String, DraftError> {
    let mut cmd = tokio::process::Command::new("gh");
    cmd.args(args).current_dir(path).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let out = cmd.output().await.map_err(|e| DraftError::new("failed", format!("gh cannot run here: {e}")))?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let kind = if text.contains("no pull requests found") { "no_pr" } else { "failed" };
        return Err(DraftError::new(kind, if text.is_empty() { format!("gh {} failed", args[0]) } else { text }));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn json_of(text: &str) -> Result<Value, DraftError> {
    serde_json::from_str(text).map_err(|e| DraftError::new("failed", format!("gh sent something that is not JSON: {e}")))
}

/// {pr: {number, url}, checks: [...], comments: [...]} for the pull request of the folder's branch.
pub async fn pr_feedback(path: &str) -> Result<Value, DraftError> {
    if crate::launch::which("gh").is_none() {
        return Err(DraftError::new("no_gh", "GitHub CLI (gh) is not installed"));
    }
    let view = json_of(&gh(path, &["pr", "view", "--json", "number,url,statusCheckRollup"]).await?)?;
    let query = format!("query={THREADS_QUERY}");
    let n = format!("n={}", view["number"]);
    let threads = json_of(&gh(path, &["api", "graphql", "-f", &query, "-F", "owner={owner}", "-F", "repo={repo}", "-F", &n]).await?)?;
    Ok(json!({"pr": {"number": view["number"], "url": view["url"].as_str().unwrap_or("")},
              "checks": parse_checks(&view["statusCheckRollup"]), "comments": parse_threads(&threads)}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rollup() -> Value {
        json!([
            {"__typename": "CheckRun", "name": "build", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "https://ci/1"},
            {"__typename": "CheckRun", "name": "lint", "status": "COMPLETED", "conclusion": "SUCCESS", "detailsUrl": "https://ci/2"},
            {"__typename": "CheckRun", "name": "e2e", "status": "IN_PROGRESS", "conclusion": ""},
            {"__typename": "CheckRun", "name": "skipme", "status": "COMPLETED", "conclusion": "SKIPPED"},
            {"__typename": "StatusContext", "context": "ci/legacy", "state": "ERROR", "targetUrl": "https://ci/3"},
            {"__typename": "StatusContext", "context": "ci/ok", "state": "SUCCESS"},
            {"__typename": "StatusContext", "context": "ci/wait", "state": "PENDING"}
        ])
    }

    #[test]
    fn check_states_and_links() {
        let got = parse_checks(&rollup());
        let states: Vec<(&str, &str)> = got.iter().map(|c| (c["name"].as_str().unwrap(), c["state"].as_str().unwrap())).collect();
        assert_eq!(states, [("build", "failing"), ("lint", "passing"), ("e2e", "pending"), ("skipme", "passing"),
                            ("ci/legacy", "failing"), ("ci/ok", "passing"), ("ci/wait", "pending")]);
        assert_eq!(got[0]["link"], "https://ci/1");
        assert_eq!(got[4]["link"], "https://ci/3");
        assert!(parse_checks(&Value::Null).is_empty());
    }

    #[test]
    fn only_unresolved_threads_and_missing_fields() {
        let data = json!({"data": {"repository": {"pullRequest": {"reviewThreads": {"nodes": [
            {"isResolved": false, "isOutdated": false, "path": "src/a.py", "line": 12,
             "comments": {"nodes": [{"author": {"login": "rev"}, "body": " Please rename this \n"}]}},
            {"isResolved": true, "path": "src/b.py", "line": 3, "comments": {"nodes": [{"author": {"login": "x"}, "body": "done"}]}},
            {"isResolved": false, "isOutdated": true, "path": "src/c.py", "line": null, "originalLine": 40,
             "comments": {"nodes": [{"author": null, "body": "old"}]}}
        ]}}}}});
        let got = parse_threads(&data);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], json!({"path": "src/a.py", "line": 12, "author": "rev", "body": "Please rename this", "outdated": false}));
        assert_eq!((got[1]["line"].as_i64(), got[1]["author"].as_str(), got[1]["outdated"].as_bool()), (Some(40), Some(""), Some(true)));
        assert!(parse_threads(&json!({})).is_empty());
    }
}
