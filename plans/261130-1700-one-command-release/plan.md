# One-command release (option A)

Goal: `scripts/release.sh X.Y.Z` releases core + web + desktop. The only manual part is a one-time
"Allow auto-merge" switch on the 3 repos. No merge by Claude, no push to a base branch.

## Flow
```
release.sh X.Y.Z
 1 core   : branch release/vX → bump version + changelog check → PR → auto-merge on green CI
 2 core   : tag vX on the merge commit → release-linux/windows start
 3 web+desktop (parallel): branch release/vX → bump tags in Cargo.toml + lock (cargo, --locked check)
            → PR → auto-merge on green CI
 4 web+desktop: tag vX on the merge commit → release workflow
 5 core   : gh workflow run assemble-bundle -f tag=vX → wait
 6 print "update in app"
```

## Phases
1. Script skeleton + dry-run mode (prints each step, changes nothing).
2. Core steps 1-2, then web/desktop steps 3-4 (reuse the exact edits done by hand for v0.2.26).
3. Step 5 + gh account switch (doquangthanh) with restore (thanhdo-ukpc) on exit, even on error.
4. Stop-and-report on any red CI; resumable (`--from <step>`).
5. Docs: how to release, in docs/.

## Status
- Phase 1, 2: done (script written; file edits tested on copies; dry-run ok).
- Phase 3, 4: folded into the script (account switch + restore, `--from`). Not run for real.
- Phase 5: done, `docs/releasing.md`.
- Auto-merge: dropped on purpose. Claude must not merge or enable auto-merge; the script waits for the human merge.

## Checks
- Dry-run prints all steps and touches nothing.
- Syntax check (`bash -n`, shellcheck if installed).
- Real run only at the next release, with the user watching. Not run before then.

## Open points
- Auto-merge must be enabled by the user on 3 repos (Settings → General → Allow auto-merge).
- Changelog text for each version is still written by a human or Claude before step 1.
- Script lives in core; it edits the web/desktop repos by path (`../drover-web`, `../drover-desktop`).
