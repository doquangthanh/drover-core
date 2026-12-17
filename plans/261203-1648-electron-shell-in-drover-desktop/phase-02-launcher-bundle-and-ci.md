# Phase 2: Launcher, bundle, updater, CI

Status: done in code (2026-12-03). Priority: high.

## Context
- `drover-web/rust/crates/drover-desktop/src/{launcher.rs,window_choice.rs,main.rs}`.
- `herd/scripts/assemble-bundle.sh`, `.github/workflows/assemble-bundle.yml`, daemon `self_update*.rs`.

## Requirements
- `drover` launcher keeps `launcher.rs` (hand-over to `dr`, self-install) and `daemon_link.rs`, drops Tauri.
  `window_choice.rs` becomes: `DROVER_WINDOW=electron|native|webview`; default stays `native` in this phase,
  `electron` becomes the default in phase 8.
- Electron app shipped unpacked (electron-builder `dir` target) inside the bundle as `drover/_internal/electron/`;
  the launcher spawns its executable with the UI hash/args.
- drover-desktop CI: build + vitest; release job uploads `drover-electron-<os>-<arch>.(tar.gz|zip)` + `.sha256`.
- `assemble-bundle.sh`: fetch and place the Electron piece; keep the layout the updater expects; test with
  `DROVER_ASSETS_DIR`.
- Updater: no separate electron-updater; the existing daemon bundle update carries Electron.

## Files
- drover-web: `rust/crates/drover-desktop/{Cargo.toml,src/main.rs,src/window_choice.rs}` (Tauri removed later in phase 8;
  here only the new choice).
- drover-desktop: `.github/workflows/electron.yml`, `electron/electron-builder.yml`.
- herd: `scripts/assemble-bundle.sh` (+ its test), docs.

## Success criteria
- `DROVER_WINDOW=electron drover` opens Electron on Linux and Windows (manual).
- Bundle script test passes with the new piece; update from the previous version keeps working (manual).

## Risks
- Bundle size +~100 MB; Windows Defender scans of the unpacked app -> sign later, note it.

## Outcome (2026-12-03)
- Launcher (`drover-web/rust/crates/drover-desktop`): `window_choice.rs` reads `DROVER_WINDOW=electron|webview|tauri`
  (default GPUI), starts `_internal/electron/drover-electron` with `DROVER_BIN` = the bundle's `dr`, falls back to
  drover-native then the web view. Linux: adds `--no-sandbox` only when AppArmor blocks user namespaces and
  `chrome-sandbox` is not setuid root (Ubuntu 23.10+ per-user installs). Tauri not removed yet (phase 8).
- Electron: `electron-builder.yml` (`--dir`, `executableName: drover-electron`, asar), `npm run pack`; `drBinary` also
  looks two folders up (bundle root).
- drover-desktop CI: `electron` job (typecheck, test, pack); release: `drover-electron-<os>-<arch>.(tar.gz|zip)` +
  `.sha256` for linux x64/arm64 and windows x64.
- herd: `assemble-bundle.sh` fetches and unpacks it into `drover/_internal/electron/` and checks the executable.
  Updates: the existing bundle swap carries it (no electron-updater).
- Checks run: launcher `cargo test` 2/2 (offline, capped); electron vitest 16/16 + tsc exit 0; `npm run pack` on Linux
  (267 MB unpacked, 116 MB tar.gz); bundle script offline with `DROVER_ASSETS_DIR` (good piece ok, piece without the
  executable refused); built `drover` in a fake bundle: `DROVER_WINDOW=electron` opened Electron (281 MB PSS) and
  passed `DROVER_BIN`; missing Electron fell back with a message.
- Not run: GitHub CI/release jobs; Windows; arm64; a real update from the previous release; Ubuntu 24.04 sandbox path.
- Risk found: Windows update swap renames top-level entries; while Electron runs from `_internal\electron`, the
  rename of `_internal` fails and the update rolls back with "close drover programs" (same as `dr tui` today).
