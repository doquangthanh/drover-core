# Releasing Drover

One release covers three repos: `drover-core`, `drover-web`, `drover-desktop`. Web and desktop lock core by git tag
(`Cargo.toml`) and by sha (`Cargo.lock`), so core is tagged first.

```
core:    PR (version + changelog) → merge → tag vX → release-linux / release-windows
web:     PR (core tag + version)  → merge → tag vX → release workflow
desktop: PR (core tag + version)  → merge → tag vX → release workflow
core:    assemble-bundle (tag=vX)
app:     Settings → update
```

## Steps

1. Write the `## X.Y.Z` section in `docs/project-changelog.md` and merge it. The script refuses to run without it.
2. Check that the three repos have no uncommitted changes to tracked files.
3. Run `scripts/release.sh X.Y.Z`. Try `--dry-run` first: it prints every step and changes nothing.
4. Merge the PRs on GitHub when the script prints `waiting for you to merge PR #N`. Merging is always done by a human.
5. When the script ends, update inside the app.

## Script options

| Option | Meaning |
|---|---|
| `--dry-run` | print the steps, change nothing |
| `--from STEP` | resume at `core-pr`, `core-tag`, `side-prs`, `side-tags` or `bundle` |

Steps never repeat work: an existing release branch PR is reused, and each wait reads the state from GitHub, so
`--from` is safe after a failure.

## What the script needs

- `gh` logged in as both `doquangthanh` (pushes) and `thanhdo-ukpc`. The script switches to the push account and
  switches back when it exits, also on error.
- `drover-web` and `drover-desktop` cloned next to core (`../drover-web`, `../drover-desktop`), or set
  `DROVER_WEB_DIR` / `DROVER_DESKTOP_DIR`.
- `cargo` in `PATH`. It only refreshes `Cargo.lock` (`cargo metadata`, no compile).
- Waits poll every 30 s for up to one hour (`RELEASE_POLL_SECS`, `RELEASE_MAX_POLLS`).

## When it stops

| Message | Do |
|---|---|
| `no '## X.Y.Z' section` | add the changelog section, run again |
| `CI failed on PR #N` | fix on the release branch, push, run again with `--from` the same step |
| `PR #N was closed without merging` | reopen or recreate the PR, run again |
| `<workflow> failed` | open the run on GitHub; fix, then re-tag by hand (delete the tag only after checking nothing uses it) |

## Status

Verified: file edits on copies of the three repos, `--dry-run`. Not yet run for a real release (PR, tag, workflow
wait and `assemble-bundle` steps): check the output of the first real run.
