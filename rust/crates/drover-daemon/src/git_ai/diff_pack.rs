//! Turn a repository's changes into a size-capped diff text that is safe to put in a prompt.
//! Lockfiles, `.env*` and key files are never included (only named in a footer); long file diffs are cut; the whole
//! text is capped. Binary files appear as git's one-line "Binary files differ" note. Port of `diff_pack.py`.

use std::sync::LazyLock;

use regex::Regex;

use crate::git::git;

pub const MAX_TOTAL: usize = 60_000;
pub const MAX_PER_FILE: usize = 8_000;
const MAX_UNTRACKED: usize = 50;
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const LOCK_NAMES: [&str; 9] = ["package-lock.json", "yarn.lock", "pnpm-lock.yaml", "Cargo.lock", "poetry.lock", "uv.lock",
    "Gemfile.lock", "composer.lock", "go.sum"];
const SECRET_SUFFIXES: [&str; 4] = [".pem", ".key", ".p12", ".pfx"];
const ENV_TEMPLATES: [&str; 3] = [".env.example", ".env.sample", ".env.template"];

static HEADER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^diff --git a/(.+?) b/(.+)$").unwrap());

#[derive(Debug, Default, PartialEq)]
pub struct Packed {
    pub text: String,
    pub truncated: bool,
    pub omitted: Vec<String>,
}

pub fn is_excluded(name: &str) -> bool {
    let name = name.replace('\\', "/");
    let base = name.rsplit('/').next().unwrap_or("");
    if LOCK_NAMES.contains(&base) || SECRET_SUFFIXES.iter().any(|s| base.ends_with(s)) || base.starts_with("id_rsa") || base.starts_with("id_ed25519") {
        return true;
    }
    (base == ".env" || base.starts_with(".env.")) && !ENV_TEMPLATES.contains(&base)
}

/// [(file name, that file's diff chunk)] in order.
pub fn split_diff(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.split_inclusive('\n') {
        if let Some(m) = HEADER.captures(line.trim_end_matches(['\r', '\n'])) {
            out.push((m[2].to_string(), line.to_string()));
        } else if let Some(last) = out.last_mut() {
            last.1.push_str(line);
        }
    }
    out
}

/// `s` cut to at most `n` bytes, on a character boundary.
fn cut(s: &str, mut n: usize) -> &str {
    if n >= s.len() { return s }
    while !s.is_char_boundary(n) { n -= 1; }
    &s[..n]
}

pub fn pack(chunks: &[(String, String)], max_total: usize, per_file: usize) -> Packed {
    let (mut res, mut used, mut parts) = (Packed::default(), 0usize, Vec::<String>::new());
    for (name, chunk) in chunks {
        if is_excluded(name) {
            res.omitted.push(name.clone());
            continue;
        }
        let chunk = if chunk.len() > per_file {
            res.truncated = true;
            format!("{}\n[... diff of this file cut ...]\n", cut(chunk, per_file))
        } else {
            chunk.clone()
        };
        if used + chunk.len() > max_total {
            res.omitted.push(name.clone());
            res.truncated = true;
            continue;
        }
        used += chunk.len();
        parts.push(chunk);
    }
    if !res.omitted.is_empty() {
        let more = res.omitted.len().saturating_sub(30);
        let shown = res.omitted.iter().take(30).cloned().collect::<Vec<_>>().join(", ") + &if more > 0 { format!(" and {more} more") } else { String::new() };
        parts.push(format!("\n[Not shown (lockfile, secret or too large): {shown}]\n"));
    }
    res.text = parts.concat();
    res
}

fn read_new_file(root: &str, name: &str, limit: usize) -> Option<(String, String)> {
    use std::io::Read;
    let mut raw = Vec::new();
    std::fs::File::open(std::path::Path::new(root).join(name)).ok()?.take(limit as u64 + 1).read_to_end(&mut raw).ok()?;
    if raw.contains(&0) {
        return Some((name.into(), format!("diff --git a/{name} b/{name}\nnew file (binary)\n")));
    }
    let body = String::from_utf8_lossy(&raw[..raw.len().min(limit)]).into_owned();
    let plus: String = body.split_inclusive('\n').map(|l| format!("+{l}")).collect();
    Some((name.into(), format!("diff --git a/{name} b/{name}\nnew file\n{plus}\n")))
}

/// Everything `git.commit` would commit: tracked changes against HEAD plus untracked files.
pub async fn commit_changes(path: &str) -> Result<Packed, String> {
    let has_head = !git(path, &["rev-parse", "--verify", "-q", "HEAD"], false).await?.trim().is_empty();
    let tracked = git(path, &["diff", "--no-color", "--no-ext-diff", if has_head { "HEAD" } else { EMPTY_TREE }], true).await?;
    let mut chunks = split_diff(&tracked);
    let names = git(path, &["ls-files", "--others", "--exclude-standard", "-z"], true).await?;
    for name in names.split('\0').filter(|n| !n.is_empty()).take(MAX_UNTRACKED) {
        if is_excluded(name) {
            chunks.push((name.into(), format!("diff --git a/{name} b/{name}\n")));
            continue;
        }
        let (root, n) = (path.to_string(), name.to_string());
        if let Ok(Some(item)) = tokio::task::spawn_blocking(move || read_new_file(&root, &n, MAX_PER_FILE)).await {
            chunks.push(item);
        }
    }
    Ok(pack(&chunks, MAX_TOTAL, MAX_PER_FILE))
}

pub async fn branch_changes(path: &str, base: &str) -> Result<Packed, String> {
    let range = format!("{base}...HEAD");
    let text = git(path, &["diff", "--no-color", "--no-ext-diff", &range], true).await?;
    Ok(pack(&split_diff(&text), MAX_TOTAL, MAX_PER_FILE))
}

async fn subjects(path: &str, args: &[&str]) -> Result<Vec<String>, String> {
    Ok(git(path, args, false).await?.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect())
}

pub async fn branch_log(path: &str, base: &str) -> Result<Vec<String>, String> {
    let range = format!("{base}..HEAD");
    subjects(path, &["log", "-n30", "--format=%s", &range]).await
}

pub async fn recent_subjects(path: &str) -> Result<Vec<String>, String> {
    subjects(path, &["log", "-n20", "--format=%s"]).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(name: &str, body: &str) -> (String, String) {
        (name.into(), format!("diff --git a/{name} b/{name}\n--- a/{name}\n+++ b/{name}\n{body}"))
    }

    #[test]
    fn excluded_names() {
        for n in ["package-lock.json", "a/b/uv.lock", ".env", "cfg/.env.local", "k/server.pem", "id_rsa", "x/id_ed25519.pub"] {
            assert!(is_excluded(n), "{n}");
        }
        for n in [".env.example", "src/app.py", "docs/environment.md", "lock.txt"] {
            assert!(!is_excluded(n), "{n}");
        }
    }

    #[test]
    fn split_diff_names_each_file() {
        let text = chunk("a.py", "+x\n").1 + &chunk("dir/b.py", "+y\n").1;
        assert_eq!(split_diff(&text).iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["a.py", "dir/b.py"]);
    }

    #[test]
    fn pack_leaves_out_secrets_and_names_them() {
        let out = pack(&[chunk("a.py", "+x\n"), chunk(".env", "+KEY=hunter2\n")], MAX_TOTAL, MAX_PER_FILE);
        assert!(out.text.contains("a.py") && !out.text.contains("hunter2"));
        assert_eq!(out.omitted, [".env"]);
        assert!(out.text.contains("Not shown"));
    }

    #[test]
    fn pack_cuts_long_files_and_caps_the_total() {
        let out = pack(&[chunk("big.py", &format!("+{}\n", "x".repeat(500)))], MAX_TOTAL, 100);
        assert!(out.truncated && out.text.contains("cut"));
        let two = [chunk("a.py", &format!("+{}\n", "x".repeat(80))), chunk("b.py", &format!("+{}\n", "y".repeat(80)))];
        let out = pack(&two, 200, MAX_PER_FILE);
        assert!(out.truncated && out.omitted == ["b.py"]);
    }

    #[test]
    fn cut_respects_character_boundaries() {
        assert_eq!(cut("ééé", 3), "é");
        assert_eq!(cut("abc", 10), "abc");
    }

    fn repo() -> String {
        let dir = std::env::temp_dir().join(format!("drover-gitai-test-{}", crate::chat::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let d = dir.to_str().unwrap().to_string();
        for args in [&["init", "-q", "-b", "main"][..], &["config", "user.email", "qa@example.com"], &["config", "user.name", "qa"], &["config", "commit.gpgsign", "false"]] {
            assert!(std::process::Command::new("git").args(args).current_dir(&d).status().unwrap().success());
        }
        d
    }

    fn run(d: &str, args: &[&str]) {
        assert!(std::process::Command::new("git").args(args).current_dir(d).status().unwrap().success(), "{args:?}");
    }

    #[tokio::test]
    async fn commit_changes_has_tracked_and_new_files_but_not_secrets() {
        let d = repo();
        std::fs::write(format!("{d}/README.md"), "hello\n").unwrap();
        run(&d, &["add", "-A"]);
        run(&d, &["commit", "-qm", "init"]);
        std::fs::write(format!("{d}/README.md"), "hello\nworld\n").unwrap();
        std::fs::write(format!("{d}/new.py"), "print('hi')\n").unwrap();
        std::fs::write(format!("{d}/.env"), "TOKEN=abc123\n").unwrap();
        std::fs::write(format!("{d}/blob.bin"), [0u8, 1, 2]).unwrap();
        let out = commit_changes(&d).await.unwrap();
        assert!(out.text.contains("+world") && out.text.contains("+print('hi')"));
        assert!(!out.text.contains("abc123") && out.omitted.contains(&".env".to_string()));
        assert!(out.text.contains("binary"));
        run(&d, &["add", "-A"]);
        run(&d, &["commit", "-qm", "feat: more"]);
        assert!(commit_changes(&d).await.unwrap().text.trim().is_empty());
        assert_eq!(recent_subjects(&d).await.unwrap()[0], "feat: more");
        std::fs::remove_dir_all(&d).ok();
    }

    #[tokio::test]
    async fn commit_changes_works_before_the_first_commit_and_branch_diff_uses_base() {
        let d = repo();
        std::fs::write(format!("{d}/a.txt"), "one\n").unwrap();
        assert!(commit_changes(&d).await.unwrap().text.contains("+one"));
        run(&d, &["add", "-A"]);
        run(&d, &["commit", "-qm", "init"]);
        run(&d, &["checkout", "-qb", "dr/task"]);
        std::fs::write(format!("{d}/f.py"), "a = 1\n").unwrap();
        run(&d, &["add", "-A"]);
        run(&d, &["commit", "-qm", "feat: add f"]);
        assert!(branch_changes(&d, "main").await.unwrap().text.contains("+a = 1"));
        assert_eq!(branch_log(&d, "main").await.unwrap(), ["feat: add f"]);
        std::fs::remove_dir_all(&d).ok();
    }
}
