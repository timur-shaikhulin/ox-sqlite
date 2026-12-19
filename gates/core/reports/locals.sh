#!/bin/bash
# Which of the safe crate's address-taken locals are Rust locals (backlog
# R-LREP, R-LOCAL1; core/reports/locals.py).
#   core/reports/locals.sh           the report: LOC_OUT/report.md, lock.txt
#   core/reports/locals.sh --check   also: the lock equals the committed one
#                             (LIB_LOCKS/locals.txt; gate
#                             `locals`); the difference is printed
#   core/reports/locals.sh --write   also: commit-ready copies: the lock, and the
#                             report into docs/locals.md (below its
#                             "## Summary" line)
# Needs the safe crate: LOC_CRATE (default build/gates/latest/crate/LIB_CRATE).
# LOC_COUNTS: a counted run's file (CRT_COUNT_LOCALS; see docs/locals.md),
# for the allocations. LOC_OUT: default build/locals.
set -uo pipefail
cd "$(dirname "$0")/../.."
. core/env.sh
crate=${LOC_CRATE:-build/gates/latest/crate/$LIB_CRATE}
out=${LOC_OUT:-build/locals}; mkdir -p "$out"
lock=$LIB_LOCKS/locals.txt
doc=${LIB_REPORT_DOCS:-docs}/locals.md
[ -f "$crate/locals.json" ] || { echo "error: no safe crate with locals.json (run ./oxlift crate)"; exit 2; }
python3 core/reports/locals.py "$crate/locals.json" "${LOC_COUNTS:--}" "$out/lock.txt" > "$out/report.md" || exit 1
sed -n '1,/^$/p' "$out/report.md"
case "${1:-}" in
  --write)
    cp "$out/lock.txt" "$lock"
    { sed -n '1,/^## Summary$/p' "$doc"; echo; cat "$out/report.md"; } > "$out/doc.md" && cp "$out/doc.md" "$doc"
    echo "== wrote $lock and $doc" ;;
  --check)
    if diff -u "$lock" "$out/lock.txt" > "$out/lock.diff"; then
      echo "== pass: the locals are the committed ones ($(grep -c ' rust$' "$lock") Rust locals of $(wc -l < "$lock"))"
    else
      echo "== FAIL: the locals differ from $lock (core/reports/locals.sh --write commits a change that is meant):"
      grep '^[-+]local' "$out/lock.diff" | head -40
      exit 1
    fi ;;
esac
