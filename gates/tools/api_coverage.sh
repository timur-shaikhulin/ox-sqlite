#!/bin/bash
# How much of SQLite's C API the safe crate covers (backlog F-COV, D20): the
# header's functions, constants, method tables, structs, callback types and
# globals against the safe crate's Level 1, `capi` (tools/api_coverage.py).
#   tools/api_coverage.sh           the report: COV_OUT/report.md, lock.txt
#   tools/api_coverage.sh --check   also: the lock equals the committed one
#                                   (tests/safe_crate/sqlite3/api-coverage.txt;
#                                   gate `api`); the difference is printed
#   tools/api_coverage.sh --write   also: commit-ready copies: the lock, and
#                                   the report into docs/api-coverage.md
#                                   (below its "## Summary" line)
# Needs the crate: COV_CRATE (default build/gates/latest/crate/ox-sqlite;
# the header's constants are its src/api_consts.rs, bindgen's).
# COV_OUT: default build/api_coverage.
set -uo pipefail
cd "$(dirname "$0")/.."
. tools/env.sh
a=$WORK/sqlite/sqlite-amalgamation-$SQLITE_VERSION
crate=${COV_CRATE:-build/gates/latest/crate/ox-sqlite}
out=${COV_OUT:-build/api_coverage}; mkdir -p "$out"
lock=tests/safe_crate/sqlite3/api-coverage.txt
doc=docs/api-coverage.md
[ -f "$crate/src/lib.rs" ] && [ -f "$crate/src/api_consts.rs" ] || { echo "error: no crate (run tools/gates.py crate_translate)"; exit 2; }
"$CLANG_C" -x c -w "-I$a" $SQLITE_CRATE_OPTIONS -fsyntax-only -Xclang -ast-dump=json "$a/sqlite3.h" > "$out/ast.json" || exit 1
python3 tools/api_coverage.py "$out/ast.json" "$crate/api.json" "$crate/src/lib.rs" "$crate/src/api_consts.rs" tests/safe_crate "$out/lock.txt" > "$out/report.md" || exit 1
sed -n '1,/^| \*\*goal/p' "$out/report.md"
case "${1:-}" in
  --write)
    cp "$out/lock.txt" "$lock"
    { sed -n '1,/^## Summary$/p' "$doc"; echo; cat "$out/report.md"; } > "$out/doc.md" && cp "$out/doc.md" "$doc"
    echo "== wrote $lock and $doc" ;;
  --check)
    if diff -u "$lock" "$out/lock.txt" > "$out/lock.diff"; then
      echo "== pass: the coverage is the committed one ($(grep -c '^function .* typed' "$lock") functions typed, $(grep -c ' tested$' "$lock") tested)"
    else
      echo "== FAIL: the coverage differs from $lock (tools/api_coverage.sh --write commits a change that is meant):"
      grep '^[-+][a-z]' "$out/lock.diff" | head -40
      exit 1
    fi ;;
esac
