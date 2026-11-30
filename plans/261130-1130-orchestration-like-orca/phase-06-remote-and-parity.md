# Phase 6 - Group messages, deny, and what is left

Priority: medium. Status: partly done. Needs phases 1-5.

## Built (checked by a real run on a scratch daemon)
- **Group messages**: `dr orchestration send --to @all | @idle | @claude | @codex | ... | @worktree:<path or folder>`.
  `orch.send` with a group address fans out one message per matching *running* worker of the run, to `dispatch:<id>`; never to the
  sender, never to the coordinator, never `worker_done`. Answer `{messages, delivered}`; the CLI says how many workers got it.
  `@idle` = workers whose pane is idle or done (waiting at their prompt). Engine: `group_targets`, `send_group` (+4 tests).
  A real run found one bug the unit tests could not (the handler did not pass the coordinator's run): fixed.
- **`deny`**: `orch.deny {dispatch, reason}` / `dr orchestration deny --dispatch D --reason "..."`: needs the worker to be running and
  blocked; presses Esc through `pane.keys` (so the existing policy `agents_may_answer_permission_prompts` applies: default `ask-user`
  forwards it to the user and nothing is sent; `always` presses it), then mails the reason to the worker (`answer`, "permission denied").
  Checked against a real Claude at its trust prompt: default policy -> "forwarded to the user", exit 4, no mail; policy always -> Claude
  got Esc and exited, the reason reached the worker's inbox, the supervisor logged the retry.

## Not built, and why
- **`approve`** (a coordinator saying yes to a worker's permission prompt): it would press an agent-specific key at a TUI prompt we cannot
  identify reliably (Claude, Codex and others differ by version). A wrong key could allow something destructive. It stays with the user.
  If wanted later: only for a prompt whose text matches a known rule, behind its own setting, and still through the policy gate.
- **Workers on another machine (`worker-start --on`)**: the hub daemon reaches remote daemons over SSH and they never call it back, but
  a worker's `dr orchestration send/check/ask` talks to *its own* daemon, which does not hold the run. Needs a design: (a) the remote daemon
  keeps an outbox the hub polls for reports, asks and answers; or (b) the whole run, coordinator included, lives on the remote machine
  (`machine=` routing already forwards `orch.*` there, not tested). Pick one before building.
- **Python daemon parity**: the Python daemon is only the fallback (`DROVER_ENGINE=python`). Porting runs, tasks, dispatches, mail, gates,
  the supervisor and `orch.*` would double the code and tests. Not done; it answers `unknown method` and the views say the server is too old.
- **TUI Runs group**: not done (no parity row, no way to look at it here).

## Todo
- [x] group messages (engine, RPC, CLI, skill text, tests, real run)
- [x] deny (RPC, CLI, skill text, real run)
- [ ] remote workers: choose (a) or (b), then build
- [ ] approve: only if wanted, with the limits above
- [ ] Python daemon port: only if wanted
- [ ] TUI group: only if wanted
