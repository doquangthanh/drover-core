---
title: Git AI - draft commit messages and PRs, send failures back to the agent
status: planned
created: 2026-11-30
---

# Git AI (idea from Orca "Git Integration")

Goal: in Changes, one click drafts a commit message and a PR title/body from the diff, using the user's own
`claude` (no extra API key). Then failing checks / PR review comments can be sent to the agent to fix.

## Repos
- Daemon (Python, aiohttp): `herd` = `src/drover/` (this repo)
- Web UI: `drover-web/frontend/src/changes/`
- Native (Rust, GPUI): `drover-desktop/rust/crates/drover-desktop-native/src/views/changes/`

## What exists today (read from code)
- `git.commit(path, message)` stages all and commits; `git.push`; `git.pr` runs `gh pr create --fill` (`src/drover/rpc/methods_git_fs.py`).
- Web: `changes/use-worktree-actions.ts` asks the user for the message, then calls those RPCs.
- Chat already talks to Claude through `claude_agent_sdk` and `find_claude_exe()` (`src/drover/chat/`).
- Send text to an agent pane: `files/send-to-agent.ts` (web), `files_send_selection` (native).
- "Checks" in Changes are LOCAL post-run checks (`check.list`), not GitHub CI.

## Phases
| # | Phase | Repo | Status |
|---|-------|------|--------|
| 1 | [Draft engine + RPC](phase-01-daemon-draft-engine.md) | herd | done |
| 1b | **Port phase 1 to the Rust daemon** (`rust/crates/drover-daemon/src/methods/files_git.rs`) | herd | done (Rust tests 16/16 + real run on a scratch Rust daemon) |
| 2 | [Web UI: Draft button, PR dialog](phase-02-web-ui.md) | drover-web | code done, browser check pending |
| 3 | [Native UI](phase-03-native-ui.md) | drover-desktop | code done, app check pending |
| 4 | [Send failures to agent](phase-04-send-failures-to-agent.md) | all | code done, app check pending |

Phase 1 must land first. 2 and 3 are independent. 4 needs 1.

## Found while starting phase 4
The daemon that really runs (`dr server run`, binary `drover-server`) is the RUST one; the Python daemon only runs with
`DROVER_ENGINE=python`. Phase 1 was written in Python only. On the Rust daemon: `git.draft_*` do not exist (Draft stays
disabled) and `git.pr` ignores `title`/`body` (always `--fill`), so an edited PR text would be silently dropped.
`review.*` and `check.*` also live only in the Rust daemon. Phase 4 needs the same work in Rust.

## Key decisions (assumptions, please confirm)
- Generator = `claude -p` one-shot via `find_claude_exe()`, on the user's subscription. No Claude found -> button disabled with a hint.
- Diff is capped (default 60 KB, per-file 8 KB); lockfiles, binaries and `.env*` are left out of the prompt.
- Output is always editable text. Nothing is committed or pushed by the draft step.
- Commit style: conventional commits unless the repo log shows another style (last 20 subjects are sent as examples).

## Out of scope (YAGNI)
- Multiple providers (Codex, Gemini) for drafting; a settings page for custom prompts (hidden `[git_ai] prompt` key later).
- Auto-commit, auto-push, auto-merge.

## Open questions
1. Draft from staged changes only, or all changes? (today `git.commit` stages everything, so plan assumes all.)
2. Is GitHub the only host? (plan assumes `gh`; no GitLab.)
