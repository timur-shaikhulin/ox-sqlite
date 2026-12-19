#!/bin/bash
# How the safe crate reaches the library's records by name: views over C's
# bytes (backlog R-MEAS, D24, D29; core/reports/records.py).
#   core/reports/records.sh           the report: REC_OUT/report.md, lock.txt
#   core/reports/records.sh --check   also: the lock equals the committed one
#                              (LIB_LOCKS/records.txt; gate
#                              `records`); the difference is printed
#   core/reports/records.sh --write   also: commit-ready copies: the lock, and the
#                              report into docs/records.md (below its
#                              "## Summary" line)
# Needs the safe crate: REC_CRATE (default build/gates/latest/crate/LIB_CRATE).
# REC_OUT: default build/records.
set -uo pipefail
cd "$(dirname "$0")/../.."
. core/env.sh
crate=${REC_CRATE:-build/gates/latest/crate/$LIB_CRATE}
out=${REC_OUT:-build/records}; mkdir -p "$out"
lock=$LIB_LOCKS/records.txt
doc=${LIB_REPORT_DOCS:-docs}/records.md
[ -f "$crate/src/lib.rs" ] && [ -f "$crate/records.json" ] || { echo "error: no safe crate (run ./oxlift crate)"; exit 2; }
python3 core/reports/records.py "$crate/records.json" "$crate/src/lib.rs" "$out/lock.txt" > "$out/report.md" || exit 1
sed -n '1,/^| stores through a pointer/p' "$out/report.md"
case "${1:-}" in
  --write)
    cp "$out/lock.txt" "$lock"
    { sed -n '1,/^## Summary$/p' "$doc"; echo; cat "$out/report.md"; } > "$out/doc.md" && cp "$out/doc.md" "$doc"
    echo "== wrote $lock and $doc" ;;
  --check)
    if diff -u "$lock" "$out/lock.txt" > "$out/lock.diff"; then
      echo "== pass: the records are the committed ones ($(grep -c ' view$' "$lock") with views; $(grep -o '\*\*[0-9]* ([0-9.]*%)\*\*' "$out/report.md" | tr -d '*') of member loads and stores through views)"
    else
      echo "== FAIL: the records differ from $lock (core/reports/records.sh --write commits a change that is meant):"
      grep '^[-+]record' "$out/lock.diff" | head -40
      exit 1
    fi ;;
esac
