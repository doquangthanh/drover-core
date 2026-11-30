# Phase 2 - Web UI: Draft button and PR dialog

Priority: high. Status: code done; not yet checked in a browser. Repo: `drover-web/frontend`. Needs phase 1.

## Context
- `src/changes/use-worktree-actions.ts` (commit, push + PR), `changes/review-bar.tsx`, `changes/changes-view.tsx`.

## Requirements
- Commit: a multi-line message box with a "Draft" button (spinner, cancel). Result fills the box; user edits, then commits.
- Push + PR: a small dialog with title + body prefilled by `git.draft_pr`; Create calls `git.pr {title, body}`.
- Disabled with a hint when the daemon says no Claude is available.
- Phone layout works (`changes-phone*.tsx`).

## Files
- Created (as built): `changes/git-ai-dialogs.tsx` (commit + PR dialogs, one file), `changes/git-ai-logic.ts` (+ `.test.ts`)
- Modify: `changes/use-worktree-actions.ts` (replace the plain prompt), `changes/changes-view.tsx`, styles

## Steps
1. `git-ai-logic.ts`: pure helpers (error mapping, subject length warning > 72).
2. `commit-box.tsx` with Draft + abort (ignore late reply after cancel or folder change).
3. `pr-dialog.tsx`; wire `pushPr` to open it.
4. Replace the old message prompt; keep `Ctrl+Enter` to commit.

## Todo
- [x] logic + vitest
- [x] commit box
- [x] PR dialog
- [ ] phone check
- [x] `tsc --noEmit` and the one new spec file

## Success
- Draft fills the box without committing; cancel leaves no change; PR created with edited title/body.
- Typecheck clean; new spec passes; manual check on a real worktree (not run yet).

## Risks
- Late reply writes into the wrong worktree: key requests by `path` + request id.
- Layout change in Changes: keep the old one-line flow reachable (empty box + Commit still works).
