# Phase 02: Drop dead DROVER_RELEASE, note Cargo version

## Context
- `.github/workflows/release-linux.yml:44-47` sets `DROVER_RELEASE: "1"`, comment "same as Windows ... (launcher.rs)" (V)
- Repo-wide grep: no reader of `DROVER_RELEASE` (no `env!`/`option_env!`/`getenv`), no `launcher.rs` in this repo (V)
- `release-windows.yml` does not set it (V)
- `rust/Cargo.toml:6` `version = "0.2.2"`; `rust/crates/drover-daemon/build.rs:4-10` takes version from `pyproject.toml`, Cargo version only as fallback (V)

## Overview
Priority P2. Status pending. Blocked by Q1 (other repos). Remove an env var that does nothing here and a comment that claims false parity; mark Cargo version as not the release version.

## Key insights
- `cargo build -p drover-cli` compiles only this repo's crates, so an env read in drover-desktop cannot be affected by this step. Unless Q1 says otherwise, removal has no runtime effect.
- Stamping Cargo.toml per release would change Cargo.lock and break `--locked`: not worth it.

## Related files
- Modify: `.github/workflows/release-linux.yml` (drop `env:` block of the Rust build step)
- Modify: `rust/Cargo.toml` (one comment line next to `version`)

## Steps
1. Confirm Q1 (grep drover-desktop / drover-web for `DROVER_RELEASE`). If a reader exists that runs at core build time, instead add the same env to `release-windows.yml` and fix the comment; stop.
2. Otherwise delete the `env: DROVER_RELEASE` lines from the Linux Rust build step.
3. Add comment in `rust/Cargo.toml`: release version lives in `pyproject.toml` (read by drover-daemon build.rs); this value is crate metadata only.

## Todo
- [ ] Q1 answered
- [ ] Env removed (or added to Windows)
- [ ] Cargo.toml comment

## Success criteria
- `grep -rn DROVER_RELEASE .github` empty (or present in both workflows).
- Release smoke still passes on `workflow_dispatch`.

## Risks
- Hidden reader outside repo: covered by step 1.

## Security
None.

## Next
None.
