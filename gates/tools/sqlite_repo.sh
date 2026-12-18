#!/bin/bash
# The ox-sqlite repository (docs/development.md, "The ox-sqlite
# repository"): SQLite's translation in a repository of its own, every file
# generated. Steps:
#   1. the crates made as the gates make them: tools/sqlite_crate.sh
#      (ox-sqlite and ox-rusqlite, with their checks);
#   2. the tree assembled (tools/sqlite_repo.py assemble): the two crates
#      (ox-rusqlite depending on ox-sqlite, beside it), the gates (step 0),
#      the root's README, licences and notice, the CI, and CHANGELOG.md,
#      computed against the clone in REPO_DIR (the previous version) when
#      there is one;
#   3. the tree checked as a user gets it: each crate built and tested from
#      the tree alone (cargo test --release);
#   4. with REPO_COMMIT=1: the tree replaces the files of REPO_DIR
#      (default $WORK/ox-sqlite, a clone of the repository, first set to
#      the remote's main: the changelog's previous version) and is
#      committed on a branch of its own when it differs, the message naming
#      SQLite's version and the two commits it was made from (REPO_TRAILER:
#      lines appended to the message). Refused when this repository, the
#      LLVM branch or the clone has uncommitted changes: the commits named
#      must reproduce the tree.
#      REPO_PUSH=1 proposes it: the branch pushed, a pull request opened
#      (REPO_PR_TRAILER: lines appended to its description) and merged
#      automatically (squashed, with the commit's message) when the CI's
#      required jobs pass; main takes nothing else (the ruleset of
#      tools/sqlite_repo.py settings). REPO_WAIT=1 also waits for the
#      merge, failing if a required job fails. REPO_NEW=1 (with REPO_COMMIT=1) makes the
#      repository anew (S-PUBREPO, D48): REPO_DIR must not exist; it is
#      made a git repository whose one commit is the tree, its remote the
#      repository's URL, and the changelog starts with this version. Its
#      push is refused unless the remote is empty: nothing is forced.
#   0. with REPO_GATES=STORE (required by REPO_COMMIT=1): the gates, in the
#      tree as gates/ (tools/gates_tree.sh: docs/ci-gates.md), STORE the
#      translation store of a passing `tools/gates.py --record STORE` at
#      this commit, so that the repository's full gates run without the
#      translator, in its CI and anywhere.
# Output in build/repo (REPO_OUT: another): tree/ is the repository's tree.
set -euo pipefail
cd "$(dirname "$0")/.."
. tools/env.sh
w=$(realpath -m "${REPO_OUT:-build/repo}")
dir=${REPO_DIR:-$WORK/ox-sqlite}
if [ "${REPO_COMMIT:-0}" = 1 ]; then
  for r in . "$LLVM_SRC"; do
    [ -z "$(git -C "$r" status --porcelain)" ] || { echo "sqlite_repo.sh: uncommitted changes in $r" >&2; exit 1; }
  done
  if [ "${REPO_NEW:-0}" = 1 ]; then
    [ ! -e "$dir" ] || { echo "sqlite_repo.sh: REPO_NEW=1 and $dir exists" >&2; exit 1; }
  else
    [ -d "$dir/.git" ] || { echo "sqlite_repo.sh: $dir is not a clone of the repository" >&2; exit 1; }
    [ -z "$(git -C "$dir" status --porcelain)" ] || { echo "sqlite_repo.sh: uncommitted changes in $dir" >&2; exit 1; }
    git -C "$dir" fetch -q origin main
    git -C "$dir" checkout -q --detach origin/main
  fi
fi
rm -rf "$w"; mkdir -p "$w"
if [ "${REPO_COMMIT:-0}" = 1 ] && [ -z "${REPO_GATES:-}" ]; then
  echo "sqlite_repo.sh: REPO_COMMIT=1 needs REPO_GATES (the store of tools/gates.py --record at this commit)" >&2; exit 1
fi
if [ -n "${REPO_GATES:-}" ]; then
  echo "== 0. the gates (log: $w/gates.log)"
  tools/gates_tree.sh "$REPO_GATES" "$w/gates" > "$w/gates.log" 2>&1 ||
    { echo "sqlite_repo.sh: the gates' tree ($w/gates.log)" >&2; tail -3 "$w/gates.log" >&2; exit 1; }
  export REPO_GATES_TREE=$w/gates
  tail -1 "$w/gates.log"
fi
echo "== 1. the crates (log: $w/safe.log)"
SQLITE_CRATE=$w/safe tools/sqlite_crate.sh > "$w/safe.log" 2>&1 ||
  { echo "sqlite_repo.sh: ox-sqlite or ox-rusqlite failed ($w/safe.log)" >&2; exit 1; }
echo "== 2. the tree"
# (the changelog: against the repository's previous tree, the clone's)
python3 tools/sqlite_repo.py assemble "$w/safe" "$w/tree" "$([ -d "$dir/.git" ] && echo "$dir")"
echo "== 3. the tree's crates, built and tested from it alone (log: $w/check.log)"
cp -r "$w/tree" "$w/check"
# (ox-rusqlite in ox-sqlite's target folder: it reuses the engine's build)
for c in ox-sqlite ox-rusqlite; do
  ( cd "$w/check/$c" && CARGO_TARGET_DIR=$w/target-${c/rusqlite/sqlite} cargo test --release --quiet ) >> "$w/check.log" 2>&1 ||
    { echo "sqlite_repo.sh: $c's tests fail in the tree ($w/check.log)" >&2; exit 1; }
  echo "pass $c"
done
if [ "${REPO_COMMIT:-0}" != 1 ]; then
  echo "== the tree: $w/tree (REPO_COMMIT=1 commits it to $dir)"
  exit 0
fi
echo "== 4. $dir"
if [ "${REPO_NEW:-0}" = 1 ]; then
  url=$(python3 -c "import sys; sys.path.insert(0, 'tools'); import sqlite_repo; print(sqlite_repo.REPO_URL)")
  git init -q -b main "$dir" && git -C "$dir" remote add origin "$url.git"
fi
find "$dir" -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +
cp -r "$w/tree/." "$dir/"
git -C "$dir" add -A
if git -C "$dir" diff --cached --quiet; then
  echo "== no change"
  exit 0
fi
sqlite=$(python3 -c "import sys; sys.path.insert(0, 'tools'); import sqlite_repo; print(sqlite_repo.facts()['SQLITE_VERSION'])")
msg="SQLite $sqlite, cpp2rs $(git rev-parse --short=10 HEAD), translator $(git -C "$LLVM_SRC" rev-parse --short=10 HEAD)

Generated by cpp2rs's tools/sqlite_repo.sh from SQLite $sqlite, cpp2rs
$(git rev-parse HEAD) and its LLVM branch
$(git -C "$LLVM_SRC" rev-parse HEAD). Nothing here is edited by hand."
[ -z "${REPO_TRAILER:-}" ] || msg="$msg

$REPO_TRAILER"
if [ "${REPO_NEW:-0}" != 1 ]; then
  branch=regen/sqlite-$sqlite-$(git rev-parse --short=10 HEAD)-$(date -u +%Y%m%d-%H%M%S)
  git -C "$dir" checkout -q -b "$branch"
fi
git -C "$dir" -c user.name=cpp2rs -c user.email=cpp2rs@localhost commit -q -m "$msg"
git -C "$dir" log --oneline -1
[ "${REPO_PUSH:-0}" = 1 ] || exit 0
if [ "${REPO_NEW:-0}" = 1 ]; then
  git -C "$dir" push -q -u origin HEAD:main
  echo "== pushed"
  exit 0
fi
git -C "$dir" push -q -u origin "$branch"
title=$(git -C "$dir" log -1 --format=%s)
body=$(git -C "$dir" log -1 --format=%b)
pr=$(cd "$dir" && gh pr create --base main --head "$branch" --title "$title" \
       --body "$body${REPO_PR_TRAILER:+

$REPO_PR_TRAILER}")
( cd "$dir" && gh pr merge "$pr" --auto --squash --subject "$title" --body "$body" )
echo "== proposed: $pr (merged when the CI's required jobs pass)"
[ "${REPO_WAIT:-0}" = 1 ] || exit 0
# (until the PR is merged, or its CI's run has ended without that: the one
# required check, "CI passed", reports only when every other job ended)
branch_runs() { cd "$dir" && gh run list --branch "$branch" --limit 1 --json status,conclusion,url --jq '.[0] | "\(.status) \(.conclusion) \(.url)"'; }
while true; do
  state=$(cd "$dir" && gh pr view "$pr" --json state --jq .state)
  [ "$state" = MERGED ] && { echo "== merged: $pr"; exit 0; }
  read -r st concl url <<< "$(branch_runs)"
  if [ "$st" = completed ] && [ "$concl" != success ]; then
    echo "sqlite_repo.sh: the CI failed ($url): $pr stays open" >&2; exit 1
  fi
  if [ "$st" = completed ]; then     # (passed: GitHub merges within a minute)
    for _ in $(seq 12); do
      sleep 10
      [ "$(cd "$dir" && gh pr view "$pr" --json state --jq .state)" = MERGED ] && { echo "== merged: $pr"; exit 0; }
    done
    echo "sqlite_repo.sh: the CI passed but $pr is not merged" >&2; exit 1
  fi
  sleep 60
done
