# System architecture

Linux release bundle (`~/.local/share/drover`): Python `dr-py` (CLI + TUI, PyInstaller) + Rust `dr` (daemon + fast CLI,
`rust/crates/drover-daemon`, binary of `drover-cli`) + the launcher `drover` (starts the daemon, then the window) and the Electron window in `_internal/electron/`, the only
desktop window (the Tauri and GPUI windows were removed, see `plans/261203-1648-electron-shell-in-drover-desktop/`).

**Three repos.** This repo (drover-core) holds the daemon, CLI, protocol and TUI. The browser UI and the launcher live in
drover-web; the Electron window (`electron/`) in drover-desktop. They meet only through the wire protocol (`/ws`, `/rpc`) and one folder
contract: the daemon serves `/ui` and `/static` from `DROVER_WEB_DIR` (`web/` + `web_dist/`, unpacked from a drover-web release;
`_internal/drover/` inside the bundle). The launcher crate depends on `drover-daemon` as a git dependency at a tag;
a release of the launcher needs the same tag as core (it installs the bundle of its own version). `scripts/assemble-bundle.sh` joins the pieces into the bundle.
`dr server run` execs `drover-server` when it sits next to `dr` (`DROVER_ENGINE=python` keeps the Python daemon).
Both daemons speak the same `/ws` + `/rpc` protocol and share `daemon.json`, `session.json`, `chats/`, so either can
take over the other's session. Windows: Python `drover.exe` (window + CLI) + Rust `dr.exe` (fast CLI + daemon) in the runtime folder.

## Windows: Rust `dr.exe` (`rust/crates/drover-cli` with the `server` feature): fast CLI and daemon
`drover-cli-windows-x64.zip` holds the Rust `dr.exe` and the Python CLI `dr-py.exe`; the daemon installs it into
`<state>/runtime/<version>/`. Agent panes get that folder first on PATH (then `shims/` with `dr.cmd`/`hd.cmd`).
```
dr.exe ─ strict parse ─ run/ls/send/read/wait/prompt/keys/wait-output/rename/kill/hook claude ─ POST /rpc ─ print
   └─ anything else, --help, unsure args, daemon unreachable ─ dr-py.exe (or drover.exe from .complete), same argv
```
Output is byte-identical to Python (`python_json.rs`: `json.dumps` style; `\r\n` newlines; same exit codes),
guarded by `tests/test_rust_fast_dr_cli_parity.py` (`DROVER_TEST_FAST_DR_BIN`). Autostart stays in Python, and so do role templates and the terminal of `dr run` without `--bg` (`dr attach`).

Daemon: `drover.exe server run` hands over to `runtime/<version>/dr.exe server run` (`cli/rust_daemon_handoff.py`);
the Python daemon runs when that runtime is not installed yet (first start of a version: it installs it), when the
Rust daemon exits during start-up, or with `DROVER_ENGINE=python`. `update.apply` in the Rust daemon runs
`drover.exe self-update <tag>` (Python swaps the exe) and restarts through the new drover.exe. ConPTY comes from a
vendored portable-pty without `INHERIT_CURSOR` (headless panes never answer its cursor query); the exit of a pane is
taken from the child process, then the pseudoconsole is closed to flush its last output.

```
drover-electron (Electron, drover-desktop, started by the drover launcher) / browser / phone
        |  http://127.0.0.1:<port>/?token=...
        v
drover-server (Rust: tokio + axum; Python fallback: aiohttp, src/drover/daemon)
  /            index.html of the React build (no-store)      DROVER_WEB_DIR/web_dist/   (from drover-web)
  /ui/         same index (kept so old links and the dev server path work)
  /ui/assets/  hashed JS/CSS/fonts, `immutable` cache
  /static/     shared runtime files: icons/material, vendor/ace, favicon, app-icon    DROVER_WEB_DIR/web/
  /ws /rpc     token-protected state stream + JSON-RPC (unchanged)
  503 "UI not installed" when web_dist is missing (daemon, CLI and tests still work)
```

## Git AI drafts (`src/drover/git_ai/` + `rpc/methods_git_ai.py`; Rust: `rust/crates/drover-daemon/src/git_ai/` + `methods/git_ai.rs`)
Both daemons carry the same code (the Rust one is the default). `git.pr_feedback` (`pr_feedback.py` / `pr_feedback.rs`) reads the PR's checks and unresolved review threads with `gh pr view` + `gh api graphql`; the UIs paste them into an agent's prompt.
`git.draft_commit` / `git.draft_pr` run on the machine that owns the repo:
`diff_pack` (git diff, drop lockfiles/secrets, cap size) -> `prompts` -> `runner` (`claude -p`, no tools, empty working
folder, one call per folder, 60 s timeout, cancel) -> parsed text returned to the UI. Errors carry `data.kind`
(`no_claude`, `busy`, `timeout`, `cancelled`, `failed`, `empty`, `nothing`). Tests replace the model with a fake program.

## Orchestration engine (Rust daemon, `src/orchestration/`)
Like Orca's Orchestrate. `model` (Run, Task, Dispatch, Message, Gate), `engine` (task readiness from dependencies,
dispatch lifecycle, `worker_done` accepted only for the active dispatch id, exit without report -> retry or fail at
3 attempts, reset), `mail` (addresses `run:`/`dispatch:`/groups, FIFO inbox, ask/answer, gates with first-answer-wins),
`store` (`orchestration.json`, atomic write, unreadable file kept as `.bak`). The engine does no I/O: the caller passes the
time and saves after a change. `handle` puts the engine behind a lock (`Ctx.orch`), saves after a change and emits `orch`.
`methods/orchestration*.rs` are the `orch.*` RPCs (off unless `orchestration.enabled`). `worker_start` makes the dispatch, the worktree
(`new-child` / `new-top-level`), then the pane (`parent` = coordinator, env `DR_ORCH_RUN/TASK/DISPATCH`, first prompt = contract + spec).
`supervisor` runs in the status tick (manager lock first, then the orchestration lock): exited worker -> dispatch failed / retried,
blocked worker -> `escalation` mail, unread mail -> a `<dr wake ...>` line queued in `ParentNotes` (typed only into an idle agent).
The CLI is `dr orchestration` / `dr orch` in `src/drover/cli/cli_commands_orchestration.py` (Python, so the fast Rust `dr` falls back to it);
it calls `orch.*` over `/rpc` and `call()` adds the caller pane from `DR_PANE_ID`. A message to a group (`@all`, `@idle`, an agent name, `@worktree:`) is
fanned out by `Engine::send_group` to the inboxes of the matching running workers; `orch.deny` presses Esc through `pane.keys` (policy gate) and mails the reason. `ask --wait` and `check --wait` poll `orch.check`.

## Space layouts: tab groups (Rust daemon, `space_layouts.rs`, `methods/space_layout.rs`; core `group_tree*.rs`)
Per space one outer pane tree; each leaf is a tab group; a group tab is a Drover terminal tab (its own inner `layout_tree` is
unchanged) or a doc (`diff`/`file`/`browser`) stored in the entry's `items`. Stored in `Manager.space_layouts` (a `Mutex`, because
`snapshot()` takes `&self`), repaired by `reconcile()` on every read, sent as `space_layouts` in the snapshot, saved in `session.json`.
Edited only through `layout.*` RPCs. Remote machines: their layouts are not shown (ids are not `alias:`-prefixed); the client makes a
default one-group layout (`Store::space_layout`). Python daemon: passes the key through, no RPCs.

## Browser proxy + Design Mode (Rust daemon, `browser_proxy/`, `methods/browser.rs`; web `drover-web/frontend/src/browser/`)
The web UI's Browser view shows a dev server of the daemon's machine in an iframe and lets the user click an element to
send it to an agent. `browser.open {url}` accepts only `localhost` / `127.0.0.1` / `::1` with a port (`target.rs`, no DNS,
never the daemon's own port) and starts a listener on a random port (also on `--host` when set): the page runs at the root
of its own origin, so root paths and the HMR websocket work and the page cannot read the daemon token or call `/rpc`.
Access: `?__drover_bp=<secret>` once -> HttpOnly cookie `drover_bp_<port>`. `forward.rs` opens a fresh loopback
connection per request (127.0.0.1, then ::1), sets `Host`/`Origin` to `localhost:<port>`, drops `Accept-Encoding`,
streams bodies, pipes websocket upgrades, drops `X-Frame-Options` and CSP, keeps self-redirects on the proxy and puts
`picker.js` into HTML pages. The picker talks to the UI by `postMessage` (hello / design / nav <-> location / pick); the
UI checks the source window and caps every field before `formatPick` pastes one text block into the agent's prompt.
Max 8 proxies (LRU), each stops after 30 idle minutes or `browser.close`. Not in the Python daemon, not for remote machines,
no https dev servers; a UI served over https cannot frame the http proxy (mixed content).

## TUI client (`src/drover/tui/`, Textual, optional extra `tui`)

`dr tui` is one more websocket client of the daemon (same `/ws` protocol as the web UI and `dr attach`). No daemon change.

```
TuiApp
 +- DaemonConnection (aiohttp ws, rpc futures, reconnect + re-attach)      daemon_ws_connection.py
 +- WorkspaceSidebar (Tree: space > tab > pane + state glyph)              workspace_sidebar.py
 +- SplitLayoutView (tab.layout -> nested Horizontal/Vertical)             split_layout_view.py
 |    +- TerminalPaneView xN (pyte screen + Line API, keys -> {"t":"in"})   terminal_pane_view.py, terminal_emulator_screen.py
 +- PrefixKeyRouter (Ctrl+A + key -> action)                               prefix_key_router.py, tui_app_actions.py
 +- RestoreStoppedDialog (session.resume / session.discard)                restore_stopped_dialog.py
```

- Terminal bytes (`out`/`replay`) go straight from the connection to the pane view; structure events (`state`,
  `status`, `pane`) become Textual messages and are coalesced into one refresh per 100 ms.
- Visible live panes are attached, hidden ones (zoom, narrow terminal, other tab) are detached.
- Layout modes by terminal size (`responsive_mode.py`): wide >= 100 columns (docked sidebar), medium 60-99
  (sidebar overlay on prefix `b`), narrow (< 60 columns or < 15 rows: one pane at a time).
- Ctrl+Q is delivered to the pane (Textual would quit); quit is prefix `d`.

## Frontend

Moved to the drover-web repo (`frontend/`, Vite + React 19 + TypeScript + Zustand): see its README. Build there with
`npm --prefix frontend run build`; the output (`src/drover/web_dist/` + `src/drover/web/`) is what `DROVER_WEB_DIR` points at.
