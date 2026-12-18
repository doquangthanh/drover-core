# Phase C: compact picks

## Requirements
- A pick adds one line to the prompt: `[Design Mode] <button.primary> src/App.tsx:12 — details: <path>.md,
  screenshot: <path>.png`; the full block (selector, HTML, styles, console, failed requests) is in the .md file.
- Files under `<state>/picks/` (newest 100 kept), written by the daemon (RPC), so it works from a browser too.

## Success criteria
- Tests for the line and the file; live: the agent reads the file by its path.

## Outcome (2026-12-14)
- herd: `browser.save_pick {text}` -> `{path}`, writes `<state>/picks/<ms>-<n>.md`, keeps the newest 100, max 256 KiB.
- web: `compactPick` (one line: element, source or selector, details file, screenshot, then `Change:`); `sendPick` saves
  the full block first; a pane on another machine, or a failed RPC (older daemon), gets the full block as before.
- Checks run: cargo `keeps_the_newest_picks` ok; `browser-logic.test.ts` 12/12; web tsc exit 0; build; live RPC on a
  test daemon wrote the file.
- Not run: a real pick sent to a real agent that reads the file.
