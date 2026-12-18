---
title: "Linux/Windows drover alignment (leftover gaps)"
description: "Close the few real Linux/Windows release and daemon gaps left after the parity work; leave OS-inherent ones alone."
status: pending
priority: P2
effort: 1.5h
branch: main
tags: [linux, windows, parity, release, ci]
created: 2026-11-23
---

# Linux/Windows drover alignment

Input: `plans/reports/researcher-linux-vs-windows-drover.md`. Follows `plans/261119-2253-windows-linux-full-parity/` (bigger parity work, mostly done).
Every claim below re-read in code on 2026-11-23 (V) unless marked G.

## Triage
| # | Difference | Verdict | Impact | Phase |
|---|---|---|---|---|
| 1 | Windows checks pyproject == tag before release; Linux does not (`release-windows.yml:20-23` vs `release-linux.yml:33-37`) | Real gap | High: on a bad tag Windows fails but Linux still attaches core assets -> half release; drover-web/desktop build core from git and get wrong version | 01 |
| 2 | Linux smoke test skips `/health` and `dr ls` that Windows runs | Real gap (test only) | Low | 01 |
| 3 | `DROVER_RELEASE=1` set on Linux build only (`release-linux.yml:47`); no reader in this repo (grep V) | Inconsistency, dead env | Low: misleading "same as Windows" comment | 02 |
| 4 | `rust/Cargo.toml:6` version 0.2.2; real version comes from pyproject via `build.rs:6-10` | Cosmetic | Very low: only build.rs fallback | 02 |
| 5 | Daemon stop: unix SIGTERM+SIGINT, Windows only Ctrl+C (`drover-daemon/src/lib.rs:238-249`) | Partly real | Low: foreground `dr server run` in a closed console window is killed without final save; debounced save (1 s) + 30 s housekeeping limit loss. Detached daemon gets no console events anyway (G) | 03 (optional) |
| 6 | Login-shell wrap only on Linux (`manager_panes.rs:113`, `launch.rs:132`) | Inherent | Windows env comes from registry, inherited by daemon; no "login shell" PATH concept. Wrapping in pwsh adds profile startup + quoting risk | not doing |
| 7 | Self-update: rename swap vs entry-by-entry swap, legacy onefile path (`self_update.rs:20-37`) | Inherent | Windows locks running exe | not doing |
| 8 | Python `installable()` false for Windows onedir (`self_update.py:47-49`) | Legacy Python daemon only; Rust daemon is the live update path | Very low | not doing (see Q3) |
| 9 | PTY/ConPTY, fg detection, paths, CREATE_NO_WINDOW, static CRT | Inherent OS shims | - | not doing |

## Phases
| Phase | What | Effort | Status |
|---|---|---|---|
| [01](phase-01-linux-release-tag-guard-and-smoke-parity.md) | Linux release: tag/pyproject guard + same smoke checks | 30m | pending |
| [02](phase-02-remove-dead-release-env-and-cargo-version-note.md) | Drop dead `DROVER_RELEASE`, note Cargo version | 20m | pending |
| [03](phase-03-windows-daemon-stop-on-console-close.md) | Optional: Windows daemon stops cleanly on console close/shutdown | 40m | pending |

## Dependencies
- 01, 02 touch only `release-linux.yml` (+ `rust/Cargo.toml` comment): do 01 then 02 (same file).
- 02 needs answer to Q1 first (drover-desktop/drover-web may read `DROVER_RELEASE` when they build core from git).
- 03 independent; verified by CI Windows job (`ci.yml` builds workspace on matrix OS).

## Verification (overall)
- Guard line tested locally in bash with a matching and a non-matching `GITHUB_REF_NAME` (light, no build).
- Workflow run via `workflow_dispatch` on a ticket branch (guard skipped without tag; smoke runs).
- No heavy local builds; Rust change checked by CI.

## Unresolved questions
1. Does any other repo (drover-desktop `launcher.rs`?) read `DROVER_RELEASE` at core build time? If yes, set it on Windows too instead of removing.
2. Cargo version: comment only (proposed) or bump to 0.2.18 each release? Bumping needs Cargo.lock update, `--locked` breaks if stamped in CI.
3. Is the Python `dr-py server` daemon still started on Windows bundles? If not, item 8 can be removed later, not aligned.
4. `release-linux.yml:23-25` apt GTK/WebKit libs: needed by `-p drover-cli` deps? Not checked; out of scope.
