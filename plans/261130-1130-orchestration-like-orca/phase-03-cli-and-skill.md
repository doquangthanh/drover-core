# Phase 3 - CLI `dr orchestration` and skill text

Priority: high. Status: done (CLI + skill text + tests; real run with the CLI passed). Repo: `herd` (`src/drover/cli`, `src/drover/skill/agent_skill_text.py`). Needs phase 2.

## Context
- The Rust fast `dr` handles run/ls/send/...; other commands fall back to Python `dr-py`, which talks to either daemon via `/rpc`.
- `agent_skill_text.py` is compiled into the Rust daemon by `build.rs`.

## Requirements
- `dr orchestration` (alias `dr orch`) with Orca's subcommands (list in phase 2), short default output ending with the
  next step, `--json`, `--full --json`; exit non-zero on a failed or unconfirmed outcome.
- Inside a worker, `DR_ORCH_*` fills `--task-id/--dispatch-id` for `send --type worker_done` and `ask`.
- Skill text: coordinator loop (create run, tasks with deps, start every ready task, end the turn, handle every mail of a
  `check` batch) and the worker contract (report once, ask via `ask`).
- Respect the Experimental setting: when off, commands print how to turn it on.

## Todo
- [x] parser + commands + tests with a fake RPC
- [x] skill text + `test_cli_parser_and_skill.py`
- [x] end-to-end with a fake coordinator script

## Success
- Python tests for the new files pass; a scripted coordinator drives the phase-2 scratch daemon. Not run yet.

## As built / differences
- Files: `cli/cli_commands_orchestration.py` (parser, handlers), `cli/cli_orchestration_format.py` (output), `tests/test_cli_orchestration.py`.
- Extra commands beyond Orca's list: `answer` (the coordinator answers a question, first answer wins), `run-list`, `run-stop`.
- `ask --wait` prints any other mail it consumes while waiting, so nothing is lost; it exits 2 on timeout.
- When orchestration is off the daemon's error (`Orchestration is off: turn it on in Settings...`) is printed, exit code 4.
- `--wait` on `check` was only tested with fakes and one immediate return; the blocking path of `ask --wait` ran for real.
