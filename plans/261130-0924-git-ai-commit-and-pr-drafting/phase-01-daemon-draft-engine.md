# Phase 1 - Daemon draft engine + RPC

Priority: high. Status: done (code + tests; not committed). Repo: `herd`.

## Context
- `src/drover/rpc/methods_git_fs.py` (`git.commit`, `git.pr`), `src/drover/git/worktree_service.py` (`wt.git`).
- `src/drover/chat/claude_locator.py` (`find_claude_exe`).

## Requirements
- `git.draft_commit {path}` -> `{message}`: subject <= 72 chars, optional body.
- `git.draft_pr {path, base}` -> `{title, body}`: from `git log base..HEAD`, `git diff --stat`, capped diff.
- `git.pr {path, title?, body?}`: when given, use `gh pr create --title --body` instead of `--fill`.
- Cancel and timeout (default 60 s); one draft per folder at a time.
- No Claude on the machine -> clear error code the UI can show.

## Architecture
```
UI --RPC--> methods_git_fs -> git_ai/diff_pack.py  (git diff, cap, drop lock/binary/.env)
                           -> git_ai/prompts.py    (commit + PR prompt text)
                           -> git_ai/runner.py     (claude -p, timeout, parse)  <- fake in tests
```
Daemon runs on the machine that owns the repo, so remote machines work the same way.

## Files
- Create: `src/drover/git_ai/{diff_pack,prompts,runner}.py`, `tests/test_git_ai_*.py`
- Modify: `src/drover/rpc/methods_git_fs.py`; `docs/system-architecture.md`

## Steps
1. `diff_pack`: run `git diff HEAD` (+ untracked names), apply caps and ignore list; return text + "truncated" flag.
2. `prompts`: commit prompt (rules: imperative, no AI mention, match repo style from last 20 subjects); PR prompt (title + "Summary" + "Test plan" body).
3. `runner`: spawn `claude -p --output-format text` with the prompt on stdin; no tools allowed; strip code fences; enforce timeout.
4. Register the 2 RPCs, extend `git.pr`. Unit tests use a fake runner (no real Claude call in tests).
5. Update architecture doc.

## Todo
- [x] diff_pack + tests (cap, lockfile, binary, `.env`)
- [x] prompts + tests (style detection)
- [x] runner + tests (timeout, fences, missing exe)
- [x] RPCs + `git.pr` title/body + tests
- [x] doc update

## Success
- `pytest tests/test_git_ai_*.py` passes (one file at a time, `--runInBand` style per resource rules).
- Manual: on a repo with a small change, RPC returns a sensible message in < 20 s. (Run on a temp repo: 2.9 s, "feat: add sub function to module m".)

## Risks / security
- Diff content leaves the machine to the user's own Claude: say so in the UI tooltip; `.env*` and key files are never included.
- Prompt injection from diff text: output is only shown as editable text, never executed.
- Huge repos: cap protects time and cost.

## Next
Phase 2 and 3 call these RPCs.
