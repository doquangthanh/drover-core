# Phase 4 - Send failures to the agent

Priority: medium. Status: code done (daemons, web, native); not yet seen in the apps. Repos: herd, drover-web, drover-desktop. Needs phase 1.

## Overview
Two sources of "please fix this", both sent to the agent pane as plain text:
1. Failed local checks (`check.list` already has step output).
2. PR review comments and failing CI on the PR (new, via `gh`).

## Requirements
- Button "Send to agent" on a failed check chip: sends step name, command, last N lines of output.
- `git.pr_feedback {path}` -> `{checks: [{name, state, link}], comments: [{file, line, author, body}]}` using `gh pr view --json` / `gh api`.
- UI list (on request: Load feedback) of unresolved comments and failing CI with "Send all to agent" / per item "Send", to the agent chosen by `pickAgentPane`.
- Text format mirrors `formatSelection` so agents already understand `path:line`.

## Files
- herd: `src/drover/rpc/methods_git_fs.py` (+ `src/drover/git_ai/pr_feedback.py`), tests with canned `gh` JSON
- web: `changes/checks-strip.tsx`, new `changes/pr-feedback-panel.tsx`, `files/send-to-agent-logic.ts` (reuse)
- native: `views/changes/*`

## Steps
1. Daemon: parse `gh` JSON (fixture-based tests; no network).
2. Web: send-from-chip; PR feedback panel.
3. Native: same.
4. Parity rows.

## Todo
- [x] pr_feedback RPC + fixture tests
- [x] web chip button, panel
- [x] native chip button, panel
- [x] parity rows

## Success
- With a fixture PR the panel lists comments; "Send" pastes formatted text into the agent pane (manual check, not run yet).

## Risks
- `gh` missing or not logged in: show a hint, not an error toast.
- Comment bodies may be long or contain secrets: cap length, user reviews before sending.
- GitHub only (GitLab out of scope).
