# Phase 01: Linux release tag guard + smoke parity

## Context
- `.github/workflows/release-windows.yml:20-23` guard step (V)
- `.github/workflows/release-linux.yml:33-37` stamp step, `:52-62` smoke test (V)

## Overview
Priority P1. Status pending. Linux release must refuse a tag whose version is not already in `pyproject.toml`, same as Windows, and run the same smoke checks.

## Key insights
- Both workflows trigger on the same `v*` tag. Today a wrong tag fails Windows but Linux still uploads `drover-core-linux-*` to the release (half release).
- Guard must run before "Stamp version from tag" (stamp hides the mismatch).
- Windows smoke also checks `/health` and `dr ls` with the daemon up; Linux checks `status` only.

## Related files
- Modify: `.github/workflows/release-linux.yml`

## Steps
1. Copy the Windows guard step into `release-linux.yml`, right after `setup-uv`, before the apt step (fail fast, before slow installs):
   `if: startsWith(github.ref, 'refs/tags/v')`, same `grep -q "^version = \"${GITHUB_REF_NAME#v}\"" pyproject.toml || { echo ... >&2; exit 1; }`.
2. In Linux "Smoke test", after the `server.info` check, add:
   - `curl -sS -o /dev/null "http://127.0.0.1:$(jq -r .port "$DROVER_STATE_DIR/daemon.json")/health"`
   - `dist/drover/dr ls`
3. Keep the step title "same checks as Windows" true.

## Todo
- [ ] Guard step added before apt step
- [ ] `/health` + `dr ls` in Linux smoke
- [ ] Local bash check of guard line (match / mismatch)

## Success criteria
- Local: `GITHUB_REF_NAME=v0.2.18 bash -c '<guard>'` exits 0; `v9.9.9` exits 1 with message.
- `workflow_dispatch` run on a ticket branch passes (guard skipped, smoke passes).

## Risks
- Pre-release tags (`v1.2.3-rc.1`): guard needs pyproject `1.2.3-rc.1`; same rule as Windows today, so consistent. Mitigation: none needed.
- Optionally make Windows guard also run first; not required.

## Security
None (CI only, no secrets touched).

## Next
Phase 02 (same file).
