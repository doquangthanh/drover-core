# Drover: Linux vs Windows build (main, v0.2.18)

Scope: read-only grep/Read. No build, test or server run. Paths relative to repo root `/home/thanhdo/PROJECT/me/herd`.
Tags: **V** = VERIFIED (read in code, file:line). **G** = GUESS (inferred, not run).

## 1. Version stamping

| Source | Value | Used by |
|---|---|---|
| `pyproject.toml:3` | 0.2.18 | Python `dr-py`, Rust daemon (see below) |
| `src/drover/__init__.py:1` | 0.2.18 | Python `__version__` (status, self-update "current") |
| `rust/Cargo.toml:4` (`workspace.package.version`) | 0.2.2 | Cargo crate metadata only |
| `rust/crates/drover-daemon/build.rs:6-10` | reads `version = ` from pyproject | `DROVER_VERSION` env, used by `server.info`, `daemon.json`, `self_update.rs:76` |

- **V** Rust daemon reports pyproject version, not Cargo 0.2.2. Both OS builds report **0.2.18** on main. Cargo 0.2.2 is stale but harmless at runtime.
- **V** `build.rs` falls back to `CARGO_PKG_VERSION` (0.2.2) only if pyproject read fails. Not hit in CI.
- **V** Both release workflows `sed` pyproject + `__init__.py` from the tag before build (`release-windows.yml` "Stamp version from tag"; `release-linux.yml` same step). Result: tag version on both.
- **V** Windows also *checks* first that pyproject already equals the tag (`release-windows.yml` step 1, exit 1 if not). Linux has no such check, so a Linux tag can ship a different Rust version than the stamp if sed misses (G, low risk).
- **V** `release-windows.yml` runs no stamp on `workflow_dispatch` (no tag): build keeps 0.2.18 from main.

## 2. Build and packaging

| Area | Linux | Windows | Ref |
|---|---|---|---|
| CI runner | ubuntu-22.04 (x64), ubuntu-24.04-arm (arm64) | windows-latest (x64 only) | release-linux.yml:14-17, release-windows.yml:12 |
| Rust static CRT | no | `RUSTFLAGS=-C target-feature=+crt-static` | release-windows.yml:50-52 |
| Env `DROVER_RELEASE=1` | set | **not set** | release-linux.yml:47 |
| Archive | `drover-core-linux-<arch>.tar.gz` | `drover-core-windows-x64.zip` | both |
| Checksum tool | sha256sum | Get-FileHash | both |
| Final bundle | `drover-linux-<arch>.tar.gz` | `drover-windows-x64.zip` + `drover.exe` download | scripts/assemble-bundle.sh:57-66 |
| Window program | Tauri `drover` ELF + GPUI `drover-native` (both built in other repos) | Tauri `drover.exe` + `drover-native.exe` | assemble-bundle.sh:14-16,44-51 |
| PyInstaller | excludes webview, qtpy, PyQt6 | bundles `winpty` ConPTY helpers, `win32timezone`, icon | packaging/drover.spec:14-17,24-29 |
| Smoke test | dr-py --help, `dr ls --names`, `dr server start`, `status`, `server.info` engine=rust, `server stop` | dr-py --help, `dr ls --names`, `server run --background`, `server.info`, `/health`, `ls`, `server stop` | release-*.yml "Smoke test" |
| Rust unit tests in CI | none in release jobs | none in release jobs | V (grep) |

- **V** `DROVER_RELEASE` is read nowhere in this repo (grep hit only in release-linux.yml:47). Comment says "same as Windows" and points to `launcher.rs`, which is not in this repo. So the parity claim is false here. Real effect lives in another repo (drover-web) (G).
- **V** `release-linux.yml:23-25` installs WebKitGTK/GTK dev libs "for the Tauri window", but this workflow builds no window. Dead weight here (G: window built in drover-web).
- **V** `rust/crates/drover-desktop/` is untracked and holds only `gen/` and `permissions/` (no Cargo.toml, not a workspace member). `frontend/` is untracked and holds only `node_modules/`. Neither is part of the build.
- **V** `rust/vendor/zed-xim-0.4.0-zed/` is untracked and not referenced by any Cargo.toml grep hit (G: leftover).

## 3. Install and update

| Area | Linux | Windows | Ref |
|---|---|---|---|
| Installer | `scripts/install.sh` (Linux only, x64 + arm64, XDG desktop entry) | `scripts/install.ps1` (no admin, Start menu .lnk, clears MOTW) | install.sh:12-19,66-80; install.ps1:1-8 |
| Install dir | `~/.local/share/drover` (per self_update_apply comment) | `%LOCALAPPDATA%\drover\app` | self_update_apply.rs:1; install.ps1:44 |
| Bundle detection | `bundle_dir()` finds folder with `dr` + `_internal` | same, plus `.exe` | self_update_apply.rs:24-36 |
| Swap step | `rename` whole folder | move entries one by one (running exe is locked) | self_update_apply.rs:114-150 |
| Legacy runtime | none | `legacy_runtime_migration.rs` (Windows only, `drover.exe` onefile + `dr.cmd` shims) | drover-daemon/src/lib.rs:26-28 |
| Python `installable()` | `is_frozen and linux` | `is_single_exe()` (onefile legacy) | src/drover/core/self_update.py:47-49 |
| Autostart | systemd `--user` unit (Python only) | Startup folder `drover-daemon.cmd` (Python only) | src/drover/cli/cli_autostart.py:14-37 |
| Rust daemon autostart | **none** (grep) | **none** (only legacy migration) | V (grep) |

- **V** `dr autostart` is Python-only on both OSes; the Rust daemon never writes a unit or Startup entry. Works only via `dr-py`.
- **V** Linux `systemd` unit points `ExecStart` at `dr` (`cli_autostart.py:30`), so it runs the Rust daemon.

## 4. Daemon runtime (drover-daemon)

| Area | Linux | Windows | Ref |
|---|---|---|---|
| Stop signal | SIGTERM + SIGINT | Ctrl+C only | drover-daemon/src/lib.rs:238-248; daemon_main.py:119-121 |
| Detach after self-update | `process_group(0)` | `CREATE_NO_WINDOW \| DETACHED_PROCESS` | lib.rs:213-216 |
| Info file perms | 0600 via mode | `icacls` grant to USERNAME | lib.rs:~205; paths.rs:71-84 |
| Child process flags | none | `CREATE_NO_WINDOW` on curl/tar/git/claude/ssh/powershell | self_update.rs:~46; self_update_apply.rs:~24; remote/ssh.rs:42; chat/cli_process.rs:72; git.rs:12; manager.rs:47 |
| SSH known_hosts sink | `/dev/null` | `NUL` | remote/ssh.rs:33 |
| Pane shell (default) | `$SHELL -l` | `pwsh`/`powershell -NoLogo`, else `COMSPEC` | Python pty_backend_factory.py:24-31 |
| Login-shell wrap of agent | yes: `zsh -l -i -c 'exec claude …'` | **no** (`cfg!(windows)` skips it) | launch.rs:130-138; manager_panes.rs:113 |
| Command resolution | plain PATH | PATHEXT: `claude` -> `.cmd`/`.exe` (npm shim trap) | launch.rs tests (windows_bare_names); pty_backend_factory.py:36-44 |
| Claude binary search | `~/.npm-global`, `/usr/local/bin`, `~/.local/bin`, `node_modules/.bin`, … | `~/.local/bin/claude.exe` only (Rust); Python also PATH + npm `claude.exe` | chat/locator.rs:29-37; claude_locator.py:12-28 |
| Dirs | XDG via `dirs` crate | `%LOCALAPPDATA%\drover` for state and config | drover-cli/src/drover_paths.rs:9-17; drover-cli/Cargo.toml:24-26 |
| Path canonicalize | plain | strip `\\?\`, case-insensitive dir compare | manager.rs:27-42; fs_access.rs:45 |

## 5. PTY and agent detection

| Area | Linux | Windows | Ref |
|---|---|---|---|
| PTY lib | portable-pty (unix pty) | portable-pty **patched** (ConPTY without INHERIT_CURSOR) | rust/Cargo.toml:14-16 (patch applies to all builds, effect only on Windows) |
| Child exit detection | reader thread EOF, then `wait()` | wait child, drop master (ConPTY holds pipe), then join reader | drover-core/src/pty.rs:81-119 |
| Foreground detection | tcgetpgrp via `process_group_leader()`; `/proc/<pid>/stat` | none; Toolhelp snapshot descendant tree + NtQueryInformationProcess | pty.rs:138-146; foreground_probe.rs:117-130; windows_process_tree.rs:1-5 |
| Process cwd | `/proc/<pid>/cwd` | PEB read (64-bit only) | foreground_probe.rs:104-110; windows_process_cwd.rs:35,90 |
| Python PTY | `posix_pty_backend.py` (ptyprocess) | `win_pty_backend.py` (pywinpty) | pty_backend_factory.py:9-18; pyproject.toml:14-15 |
| Foreground (Python) | `/proc` tpgid | `None` | core/foreground_process_probe.py:20-33 |
| Attach terminal | termios raw mode | SetConsoleMode VT | cli/cli_attach_terminal.py:24-58 |
| Ctrl+C in `dr` | default SIGINT | console handler (exit 130 / ignore while child runs) | drover-cli/src/ctrl_c_handling.rs:5-37 |
| Test coverage | `#[cfg(unix)]` PTY tests only | Windows-only tests inside `windows_bare_names` | pty.rs:149; launch.rs tests |

- **V** Agent detection on Windows does not use the terminal's foreground group. It walks the shell's child processes (`windows_process_tree.rs`). Nearest descendant wins. Linux uses fg pgid, then argv and env hint for the group (`foreground_probe.rs:104-130`).
- **G** Windows detection may miss agents launched through a wrapper that exits early (the `.cmd` shim chain). Not tested in repo.

## 6. Feature gaps

| Feature | Linux | Windows | Status |
|---|---|---|---|
| Resume panes (`session.resume`, restore dialog, `resume_all`) | yes | yes | Same code. resume cmds `settings.rs:34-37` for claude/codex/gemini/opencode. **V** |
| Worktree | yes (drover-proto `changes.rs`) | yes; `NO_CONSOLE` on git only in Python worktree_service.py:12 | Same feature. Only spawn flags differ. **V** |
| Claude subagent hooks (`with_subagent_hooks`) | yes | yes; writes `--settings <file>` | Same code. Hook command path with spaces on Windows: G risk. **V**/G |
| Codex / Gemini / OpenCode session tracking | `resume` commands only | same | No per-OS gap in code. Session-id locator only for claude. **V** |
| Claude session locator (`chat/locator.rs`) | many known folders | `~/.local/bin/claude.exe` only | Platform gap. **V** |
| Mouse forwarding (DEC 1000/1002/1003/1006) | yes | yes | Pure Python + Rust core, no `cfg`. **V** |
| Desktop notify | `notify-send` (Linux), osascript (macOS) | PowerShell WinRT toast | Two impls: Rust `notify.rs:66-100`, Python `desktop_notifier`. Which one runs on Linux is G (probably Rust daemon). |
| Self-update | Linux bundle: download, sha256, rename swap | Windows bundle, entry-by-entry swap, legacy onefile path | **V** both paths present |
| Autostart | systemd user unit (Python) | Startup folder (Python) | Python only, both OSes. **V** |
| Window open (`dr app`) | detached via setsid, webbrowser fallback | `DETACHED_PROCESS` | `open_app_window.py:40-44`. **V** |
| Windows CLI runtime (`dr.exe` fast path) | no | yes (`windows_cli_runtime_installer.py`, zip) | Windows only. **V** |
| Ctrl+C handling | default | console handler | Windows only. **V** |
| Pane env shell wrap | yes | no | Windows lacks login-shell env (PATH from profile). **V** |

## 7. Summary of real Linux/Windows divergence

1. **Shell wrap**: Linux agents start in a login shell (profile PATH, aliases). Windows does not. Biggest behavioral gap. **V**
2. **Foreground detection**: Linux uses terminal fg group, Windows uses descendant walk. Different results for wrapper scripts. **V**/G
3. **Autostart**: Python only, uses systemd on Linux. The Rust daemon has no autostart code. **V**
4. **Parity comment**: `DROVER_RELEASE=1` on Linux only, reader not in repo. **V**
5. **Version**: Cargo 0.2.2 vs pyproject 0.2.18 is cosmetic. Runtime reports 0.2.18 on both. **V**

## Unresolved questions

1. Which reader uses `DROVER_RELEASE` (launcher.rs in drover-web?), and does Linux really need it? Check drover-web repo.
2. Is the Tauri window built in drover-web only? Confirm `release-linux.yml` apt libs are safe to drop (not run here).
3. Does Windows agent detection work with the npm `claude.cmd` -> `cmd.exe` -> node chain in practice? Not run.
4. Should the Linux release workflow get the same tag-vs-pyproject check as Windows?
5. Which notify path is live on Linux (Rust `notify.rs` vs Python `desktop_notifier`)?
6. Is the untracked `rust/vendor/zed-xim-0.4.0-zed/` needed? No reference found.
7. The Python `is_single_exe` self-update path for Windows: still needed after the onedir bundle switch?
