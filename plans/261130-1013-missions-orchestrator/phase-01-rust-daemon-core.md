# Phase 1 - Daemon core (Rust)

Priority: high (everything needs it). Status: todo. Repo: `herd`, crate `rust/crates/drover-daemon`.

## Context (read from code)
- `persistence.rs`: `serialize(m)` writes session.json (spaces, tabs, panes); format shared with the Python daemon;
  `resume()` creates new panes (new ids) from `stopped` entries.
- `manager_panes.rs`: `NewPane { parent, cwd, outlive_parent, ... }`, `Policy::check_spawn(live, parent_depth)`.
- `messages_log.rs`: `OrchestrationPolicy` (max_panes, max_depth). `methods/mod.rs` TABLE lists method groups.
- `parent_notes.rs`, `methods/wait_children.rs`: how `<dr from=...>` lines reach a parent's prompt.
- `methods/files_git.rs` + `git.rs`: `create_worktree`, `changed_files`, `remove_worktree` (refuses dirty).

## Requirements
- Model `Mission {id, name, goal, status: planning|running|review|done|cancelled, coordinator: pane|null, dir, created_at,
  members: [Member {id, repo_path, space_id, branch, base, worktree_path, name, pane_id|null, report?}]}` stored in
  `missions.json` next to session.json (own file: the Python daemon never sees it).
- RPC: `mission.create {name, goal, repos[], coordinator_command?}`, `mission.list`, `mission.get`, `mission.add_repo`,
  `mission.start_member {mission, member, prompt, agent?}`, `mission.report {member, outcome, summary, files?}`,
  `mission.note {text}`, `mission.set_status`, `mission.close {remove_worktrees?}`, `mission.stop_all`.
- Derived (never stored): member `state` (pane state or `stopped`), `changes` (files, +/-), mission roll-up (needs-you).
- Event `mission` in the combined state so UIs update live.
- Limit `max_members` (default 5) on top of existing max_panes / max_depth.
- Env `DR_MISSION_DIR`, `DR_MISSION_ID`, `DR_MISSION_MEMBER` in member panes; files `MISSION.md`, `report-<name>.md`.
- Resume: after `session.resume`, re-point a member whose `(space_id, name)` matches a stopped pane.
- Nothing pushes, opens PRs or merges.

## Files
- Create: `src/missions/{mod,model,store,derive,brief}.rs`, `src/methods/missions.rs`, tests next to each module
- Modify: `src/methods/mod.rs`, `src/lib.rs`, `src/ctx.rs` (store handle), `src/persistence.rs` (re-point hook),
  `src/manager_panes.rs` (env + member_of), `src/messages_log.rs` (max_members), `default_settings.toml`
- Docs: `docs/system-architecture.md`, `docs/project-changelog.md`

## Steps
1. Model + store (atomic write, load tolerant of unknown fields) with unit tests.
2. `mission.create`: validate repos (git repo, base exists), create worktrees with `git::create_worktree`, write MISSION.md
   skeleton, start the coordinator pane in the mission dir with the brief (phase 2 provides the text), register members.
3. `mission.start_member`: spawn pane (`parent = coordinator`, cwd = worktree, env), enforce limits, set `pane_id`.
4. `mission.report`: store outcome, write `report-<name>.md`, type a one-line note into the coordinator prompt (bracketed
   paste, no Enter), emit the `mission` event.
5. Derived state + event wiring; `mission.close` / `stop_all` (remove only clean worktrees).
6. Resume re-pointing + test with a fake restart.
7. Method table, settings, docs. Run a real scratch daemon end to end with a fake `claude` (as in the Git AI check).

## Todo
- [ ] model + store + tests
- [ ] create / start_member / report / note / status / close / stop_all
- [ ] derived state + `mission` event
- [ ] resume re-point + test
- [ ] limits (max_members)
- [ ] docs + real run on a scratch daemon

## Success
- `cargo test -p drover-daemon` passes (capped, in the scratch copy: the stray `rust/crates/drover-desktop/` folder breaks
  the workspace, see the Git AI notes).
- Scratch daemon: create a mission over 2 temp repos, coordinator starts 2 workers, both report, roll-up reaches `review`.
  Not run yet.

## Risks / security
- A worker report is text from an agent: shown as text only, never executed; sizes capped.
- Closing must never delete a dirty worktree (`remove_worktree` already refuses).
- Cost runaway: `max_members`, `max_panes`, `stop_all`, all permission prompts still go to the user.
