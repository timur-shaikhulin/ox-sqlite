#!/bin/bash
# Moves cpp2rs's LLVM branch (cpp2rs-rust) onto a newer upstream LLVM, with
# no upstream history (backlog D15). The branch's repository has:
#   main         one commit per upstream version taken: "LLVM main at <commit>",
#                that commit's tree without .github/ (upstream's CI: it
#                cannot run there, and GitHub refuses to take workflow files
#                without a further token scope), without its history;
#   cpp2rs-rust  cpp2rs's commits on top of main's tip.
# Steps:
#   1. fetch upstream's commit (default: the tip of its main), depth 1;
#   2. a snapshot commit of its tree (less .github/) on top of main;
#   3. git rebase --onto: cpp2rs's commits only, onto the snapshot;
#   4. main moved to the snapshot; LLVM_COMMIT in toolchain.lock;
#      patches/cpp2rs-clang.patch regenerated.
# A conflict in 3 stops the script: resolve it, `git rebase --continue` in
# $LLVM_SRC until it finishes, then `tools/llvm_rebase.sh --finish`.
# The rebase changes the sources: never while gates run. Afterwards:
# tools/setup_llvm.sh (rebuild), tools/check_toolchain.sh, tools/gates.sh,
# then push: git -C $LLVM_SRC push cpp2rs main; git push -f cpp2rs cpp2rs-rust.
# Usage: tools/llvm_rebase.sh [UPSTREAM_COMMIT | --finish]
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
. "$here/tools/env.sh"
g() { git -C "$LLVM_SRC" "$@"; }
pending=$(g rev-parse --git-dir)/cpp2rs-rebase   # (the snapshot being moved to)
upstream=https://github.com/llvm/llvm-project
die() { echo "llvm_rebase: $*" >&2; exit 1; }

finish() {
  local snap new
  snap=$(cat "$pending")
  new=$(g log -1 --format=%B "$snap" | sed -n '1s/^LLVM main at \([0-9a-f]\{40\}\)$/\1/p')
  [ -n "$new" ] || die "$snap is not a snapshot commit"
  g merge-base --is-ancestor "$snap" cpp2rs-rust || die "cpp2rs-rust is not on $snap yet (rebase unfinished?)"
  g update-ref -m "llvm_rebase: snapshot of $new" refs/heads/main "$snap"
  sed -i -E "s|^LLVM_COMMIT=[0-9a-f]{40}( +# llvm/llvm-project main, ).*|LLVM_COMMIT=$new\\1$(g log -1 --format=%cs "$snap") ($(major "$snap")-dev)|" "$here/toolchain.lock"
  g diff "$snap" cpp2rs-rust > "$here/patches/cpp2rs-clang.patch"
  rm -f "$pending"
  echo "cpp2rs-rust is on LLVM $new; toolchain.lock and the patch updated."
  echo "next: tools/setup_llvm.sh; tools/check_toolchain.sh; tools/gates.sh; push (see this script's header)"
}
# A commit's tree without .github/ (cpp2rs's commits never touch it).
strip() { g ls-tree "$1^{tree}" | grep -vP '\t\.github$' | g mktree; }
major() { g show "$1:cmake/Modules/LLVMVersion.cmake" | sed -nE 's/.*set\(LLVM_VERSION_MAJOR ([0-9]+)\).*/\1/p' | head -1; }

if [ "${1:-}" = --finish ]; then finish; exit 0; fi
[ ! -e "$pending" ] || die "a rebase is pending ($(cat "$pending")): finish it (--finish) or remove $pending"
[ "$(g rev-parse --abbrev-ref HEAD)" = cpp2rs-rust ] || die "$LLVM_SRC is not on the branch cpp2rs-rust"
[ -z "$(g status --porcelain --untracked-files=no)" ] || die "$LLVM_SRC has uncommitted changes"
base=$(g rev-parse main)
g merge-base --is-ancestor "$base" cpp2rs-rust || die "cpp2rs-rust is not on main"
g fetch -q --depth 1 "$upstream" "${1:-main}"
new=$(g rev-parse FETCH_HEAD)
tree=$(strip "$new")
[ "$tree" != "$(g rev-parse "$base^{tree}")" ] || { echo "already on $new's tree"; exit 0; }
# The snapshot: upstream's tree (less .github/), author and date (the same commit from the
# same upstream commit and main, on any machine).
d=$(g log -1 --format=%cI "$new")
snap=$(GIT_AUTHOR_NAME=cpp2rs GIT_AUTHOR_EMAIL=cpp2rs@localhost GIT_AUTHOR_DATE=$d \
       GIT_COMMITTER_NAME=cpp2rs GIT_COMMITTER_EMAIL=cpp2rs@localhost GIT_COMMITTER_DATE=$d \
       g commit-tree "$tree" -p "$base" -m "LLVM main at $new

The tree of llvm/llvm-project's commit $new
($(g log -1 --format='%ci: %s' "$new")), without its history
and without .github/ (upstream's CI, which cannot run here).
Each later update from upstream is one commit like this on top
(cpp2rs's tools/llvm_rebase.sh).")
echo "$snap" > "$pending"
echo "rebasing $(g rev-list --count "$base"..cpp2rs-rust) commits onto LLVM $new"
g rebase -q --onto "$snap" "$base" cpp2rs-rust ||
  die "stopped on a conflict: resolve it in $LLVM_SRC, git rebase --continue, then tools/llvm_rebase.sh --finish"
finish
