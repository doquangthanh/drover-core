# Phase 03 (optional): Windows daemon stops cleanly on console close/shutdown

## Context
- `rust/crates/drover-daemon/src/lib.rs:238-249` `stop_on_signal`: unix SIGTERM+SIGINT, else `tokio::signal::ctrl_c()` only (V)
- `rust/crates/drover-daemon/src/ctx.rs:51` `request_stop`, `:69` `save_now` (V)
- tokio `signal` feature already on (`drover-daemon/Cargo.toml:22`) (V)

## Overview
Priority P3. Status pending. Do only if user wants it. Unix analogue of SIGTERM on Windows is console close / logoff / shutdown events; today they kill a foreground `dr server run` without the final save.

## Key insights
- Background daemon is spawned with `DETACHED_PROCESS` (lib.rs:216): no console, so these events do not reach it (G). Benefit limited to foreground `dr server run` in a terminal window.
- Loss today is small: debounced save ~1 s after change + 30 s housekeeping save.

## Related files
- Modify: `rust/crates/drover-daemon/src/lib.rs` (`stop_on_signal`, ~8 lines)

## Steps
1. Replace the `#[cfg(not(unix))]` branch with a `#[cfg(windows)]` block using `tokio::signal::windows::{ctrl_c, ctrl_break, ctrl_close, ctrl_shutdown}`; `select!` on all, then fall through to `ctx.request_stop()`. Keep a `#[cfg(not(any(unix, windows)))]` `ctrl_c` fallback only if other targets matter (they do not today: skip).
2. On `Err` from any `ctrl_*()` setup, return like the unix branch does.
3. Close event gives ~5 s before Windows kills the process: `request_stop` must save first (check order in ctx.rs).

## Todo
- [ ] Windows branch with ctrl_c/break/close/shutdown
- [ ] CI Windows build green

## Success criteria
- CI `ci.yml` Windows matrix job compiles and tests pass (cfg(windows) code is only built there).
- Manual on Windows (not automatable here): `dr server run` in a window, close the window, `state` file updated on restart.

## Risks
- Behavior change small; unclear value (G). If not wanted, drop this phase.

## Security
None.

## Next
None.
