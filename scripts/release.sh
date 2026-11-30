#!/usr/bin/env bash
# One-command release for drover-core + drover-web + drover-desktop.
# Usage: scripts/release.sh X.Y.Z [--dry-run] [--from STEP]
# Plan: plans/261130-1700-one-command-release/plan.md
set -euo pipefail

STEPS=(core-pr core-tag side-prs side-tags bundle)
PUSH_ACCOUNT=doquangthanh
DEFAULT_ACCOUNT=thanhdo-ukpc
CORE_DIR=$(cd "$(dirname "$0")/.." && pwd)
WEB_DIR=${DROVER_WEB_DIR:-$CORE_DIR/../drover-web}
DESKTOP_DIR=${DROVER_DESKTOP_DIR:-$CORE_DIR/../drover-desktop}

usage() { echo "usage: $0 X.Y.Z [--dry-run] [--from ${STEPS[*]// /|}]" >&2; exit 2; }

VERSION=""; DRY=0; FROM="${STEPS[0]}"
while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) DRY=1 ;;
    --from) shift; FROM="${1:-}" ;;
    -h|--help) usage ;;
    -*) usage ;;
    *) VERSION="$1" ;;
  esac
  shift
done
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || usage
printf '%s\n' "${STEPS[@]}" | grep -qx -- "$FROM" || usage
TAG="v$VERSION"

say() { echo "[release $TAG] $*"; }
# run CMD...: print it; execute only when not a dry run
run() { if [ "$DRY" = 1 ]; then say "(dry-run) $*"; else say "+ $*"; "$@"; fi; }

# gh needs the push account; always hand it back, even on error.
restore_account() { [ "$DRY" = 1 ] || gh auth switch -u "$DEFAULT_ACCOUNT" >/dev/null 2>&1 || true; }
trap restore_account EXIT
[ "$DRY" = 1 ] || gh auth switch -u "$PUSH_ACCOUNT" >/dev/null

preflight() {
  local d
  for d in "$CORE_DIR" "$WEB_DIR" "$DESKTOP_DIR"; do
    [ -d "$d/.git" ] || { say "not a git repo: $d"; exit 1; }
    if [ -n "$(git -C "$d" status --porcelain --untracked-files=no)" ]; then
      say "uncommitted changes in $d"; exit 1
    fi
  done
  say "preflight ok (core=$CORE_DIR web=$WEB_DIR desktop=$DESKTOP_DIR)"
}

ORG=doquangthanh
POLL=${RELEASE_POLL_SECS:-30}
MAX_POLLS=${RELEASE_MAX_POLLS:-120}   # 120 x 30s = 1 hour per wait
BRANCH="release/$TAG"

# ---- file edits (pure, testable on a copy) ----------------------------------
# core: pyproject.toml, __init__.py, uv.lock. The changelog must already have "## X.Y.Z".
bump_core() { # DIR OLD NEW
  local d=$1 old=$2 new=$3
  grep -q "^## $new\b" "$d/docs/project-changelog.md" || { say "docs/project-changelog.md has no '## $new' section; write it first"; return 1; }
  sed -i "s/^version = \"$old\"/version = \"$new\"/" "$d/pyproject.toml"
  sed -i "s/__version__ = \"$old\"/__version__ = \"$new\"/" "$d/src/drover/__init__.py"
  perl -0pi -e "s/(name = \"drover\"\nversion = \")\Q$old\E\"/\${1}$new\"/" "$d/uv.lock"
}
# web/desktop: workspace version, every drover-core git tag, then let cargo refresh the lock.
bump_side() { # DIR OLD NEW
  local d=$1 old=$2 new=$3 f
  sed -i "s/^version = \"$old\"/version = \"$new\"/" "$d/rust/Cargo.toml"
  grep -rl --include=Cargo.toml "$ORG/drover-core" "$d/rust" | while read -r f; do
    sed -i "/$ORG\/drover-core/s/tag = \"v$old\"/tag = \"v$new\"/" "$f"
  done
  (cd "$d/rust" && cargo metadata --format-version 1 >/dev/null && cargo metadata --locked --format-version 1 >/dev/null)
}
current_version() { sed -n 's/^version = "\(.*\)"/\1/p' "$1" | head -1; }

# ---- GitHub helpers ---------------------------------------------------------
# Merging is always done by a human on GitHub; the script only waits for it.
# owner/repo from the origin remote (the local folder name can differ, e.g. core lives in "herd")
slug() { git -C "$1" remote get-url origin | sed -E 's#^.*[:/]([^/]+/[^/]+)$#\1#; s#\.git$##'; }
pr_number() { gh pr list -R "$1" --head "$BRANCH" --state all --json number --jq '.[0].number'; }

open_pr() { # DIR SLUG  (commit + push + PR; reuses an existing PR)
  local d=$1 s=$2 n
  n=$(pr_number "$s" || true)
  if [ -n "$n" ]; then say "$s: PR #$n already exists"; return 0; fi
  run git -C "$d" add -u
  run git -C "$d" commit -q -m "chore(release): $VERSION"
  run git -C "$d" push -q -u origin "$BRANCH"
  run gh pr create -R "$s" --base main --head "$BRANCH" --title "chore(release): $VERSION" \
    --body "## Summary

Release $TAG: version and tag bump.

## Evidence

- **Before:** $s at the previous release.
  **After:** $s ready for $TAG (CI on this PR).

## Merge Danger

**Door:** two-way until the tag is pushed.

**Blast Radius:** the release build"
}

wait_merged() { # SLUG  -> prints merge commit sha
  local s=$1 n i st
  n=$(pr_number "$s")
  [ -n "$n" ] || { say "$s: no PR for $BRANCH"; return 1; }
  for ((i = 0; i < MAX_POLLS; i++)); do
    st=$(gh pr view "$n" -R "$s" --json state --jq .state)
    case "$st" in
      MERGED) gh pr view "$n" -R "$s" --json mergeCommit --jq .mergeCommit.oid; return 0 ;;
      CLOSED) say "$s: PR #$n was closed without merging" >&2; return 1 ;;
    esac
    if gh pr checks "$n" -R "$s" 2>/dev/null | grep -qE '\bfail\b'; then say "$s: CI failed on PR #$n" >&2; return 1; fi
    say "$s: waiting for you to merge PR #$n ($st)" >&2; sleep "$POLL"
  done
  say "$s: timed out waiting for PR #$n" >&2; return 1
}

tag_and_push() { # DIR SHA
  run git -C "$1" fetch -q origin
  run git -C "$1" tag "$TAG" "$2"
  run git -C "$1" push -q origin "$TAG"
}

wait_workflow() { # SLUG WORKFLOW
  local s=$1 w=$2 i r
  for ((i = 0; i < MAX_POLLS; i++)); do
    r=$(gh run list -R "$s" --workflow "$w" --branch "$TAG" --limit 1 --json status,conclusion --jq '.[0] | "\(.status) \(.conclusion // "")"' 2>/dev/null || true)
    case "$r" in
      "completed success") say "$s: $w ok"; return 0 ;;
      completed*) say "$s: $w failed ($r)"; return 1 ;;
    esac
    sleep "$POLL"
  done
  say "$s: $w timed out"; return 1
}

side_dirs() { echo "$WEB_DIR" "$DESKTOP_DIR"; }

# ---- steps ------------------------------------------------------------------
step_core_pr() {
  local old; old=$(current_version "$CORE_DIR/pyproject.toml")
  say "core: $old -> $VERSION"
  if [ "$DRY" = 1 ]; then say "(dry-run) branch $BRANCH, bump_core, open PR, wait for merge"; return 0; fi
  git -C "$CORE_DIR" fetch -q origin main
  git -C "$CORE_DIR" checkout -q -B "$BRANCH" origin/main
  bump_core "$CORE_DIR" "$old" "$VERSION"
  open_pr "$CORE_DIR" "$(slug "$CORE_DIR")"
  wait_merged "$(slug "$CORE_DIR")" >/dev/null
}
step_core_tag() {
  local s sha; s=$(slug "$CORE_DIR")
  if [ "$DRY" = 1 ]; then say "(dry-run) tag $TAG on the merge commit of $BRANCH; wait release-linux, release-windows"; return 0; fi
  sha=$(wait_merged "$s")
  tag_and_push "$CORE_DIR" "$sha"
  wait_workflow "$s" release-linux.yml
  wait_workflow "$s" release-windows.yml
}
step_side_prs() {
  local d old
  if [ "$DRY" = 1 ]; then say "(dry-run) web + desktop: branch $BRANCH, bump_side (tag $TAG), open PRs, wait for merge"; return 0; fi
  for d in $(side_dirs); do
    old=$(current_version "$d/rust/Cargo.toml")
    git -C "$d" fetch -q origin main
    git -C "$d" checkout -q -B "$BRANCH" origin/main
    bump_side "$d" "$old" "$VERSION"
    open_pr "$d" "$(slug "$d")"
  done
  for d in $(side_dirs); do wait_merged "$(slug "$d")" >/dev/null; done
}
step_side_tags() {
  local d sha
  if [ "$DRY" = 1 ]; then say "(dry-run) web + desktop: tag $TAG on the merge commits; wait release workflow"; return 0; fi
  for d in $(side_dirs); do
    sha=$(wait_merged "$(slug "$d")")
    tag_and_push "$d" "$sha"
  done
  for d in $(side_dirs); do wait_workflow "$(slug "$d")" release.yml; done
}
step_bundle() {
  run gh workflow run assemble-bundle.yml -R "$(slug "$CORE_DIR")" -f "tag=$TAG"
  [ "$DRY" = 1 ] && return 0
  sleep 15
  local id; id=$(gh run list -R "$(slug "$CORE_DIR")" --workflow assemble-bundle.yml --limit 1 --json databaseId --jq '.[0].databaseId')
  gh run watch "$id" -R "$(slug "$CORE_DIR")" --exit-status >/dev/null
}

[ -z "${RELEASE_SOURCE_ONLY:-}" ] || return 0 2>/dev/null || exit 0
preflight
started=0
for s in "${STEPS[@]}"; do
  [ "$s" = "$FROM" ] && started=1
  [ "$started" = 1 ] || { say "skip $s (before --from)"; continue; }
  say "== step: $s"
  "step_${s//-/_}"
done
say "done. Update inside the app (Settings → update)."
