#!/bin/bash
# The generated repository's gates/ (docs/ci-gates.md): everything its full
# gates need, without the translator.
# Usage: tools/gates_tree.sh STORE OUT
#   STORE  the translation store of a passing `tools/gates.py --record STORE`
#          made by the LLVM branch's HEAD from the same translation inputs
#          as this repository's HEAD (tools/tstore.py INPUTS: the same
#          commit, or a later one that changed nothing the translation
#          reads), neither with uncommitted changes (its STORE.json says so;
#          GATES_DIRTY=1: the working tree's files and any store, for trying
#          it here)
#   OUT    made anew:
#     run, README.md        the one command, and what it runs
#     tools/ tests/ runtime/ docs/crate/ docs/repo/ docs/ci-gates.md
#     sqlite.options toolchain.lock LICENSE-*
#                           the gates' sources as here (not the translator's:
#                           rules/, patches/)
#     translations/         STORE (tools/tstore.py)
#     data/                 the datasets (tools/gates_data.sh; GATES_DATA=DIR:
#                           one made before)
set -euo pipefail
cd "$(dirname "$0")/.."
. tools/env.sh
store=$(realpath "$1"); out=$(realpath -m "$2")
[ -f "$store/STORE.json" ] || { echo "gates_tree.sh: $store is no translation store" >&2; exit 1; }
if [ "${GATES_DIRTY:-0}" != 1 ]; then
  python3 - "$store/STORE.json" "$(git rev-parse HEAD)" "$(git -C "$LLVM_SRC" rev-parse HEAD)" <<'P' || exit 1
import json, sys
sys.path.insert(0, "tools")
import tstore
s = json.load(open(sys.argv[1]))
bad = []
same = s["cpp2rs"] == sys.argv[2] or s.get("inputs") == tstore.inputs(".")
if not same or s["cpp2rs_changes"]:
    bad.append(f"made from cpp2rs {s['cpp2rs'][:10]} with {s['cpp2rs_changes']} changes; HEAD {sys.argv[2][:10]} "
               "translates other inputs")
if s["translator"] != sys.argv[3] or s["translator_changes"]:
    bad.append(f"made by translator {s['translator'][:10]} with {s['translator_changes']} changes, its HEAD is {sys.argv[3][:10]}")
if bad:
    sys.exit("gates_tree.sh: the store is not this commit's (tools/gates.py --record again): " + "; ".join(bad))
P
  [ -z "$(git status --porcelain)" ] || { echo "gates_tree.sh: uncommitted changes here" >&2; exit 1; }
fi
parts=(tools tests runtime docs/crate docs/repo docs/ci-gates.md sqlite.options toolchain.lock LICENSE-MIT LICENSE-APACHE)
rm -rf "$out"; mkdir -p "$out"
if [ "${GATES_DIRTY:-0}" = 1 ]; then
  git ls-files -z --cached --others --exclude-standard -- "${parts[@]}" | while IFS= read -r -d '' f; do
    [ -f "$f" ] && install -D -m "$(stat -c %a "$f")" "$f" "$out/$f"
  done
else
  git archive HEAD -- "${parts[@]}" | tar -x -C "$out"
fi
c=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["cpp2rs"])' "$store/STORE.json")
l=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["translator"])' "$store/STORE.json")
python3 tools/sqlite_repo.py fill docs/repo/gates-README.md "$out/README.md" "CPP2RS_COMMIT=$c" "LLVM_BRANCH_COMMIT=$l"
install -m 755 docs/repo/gates-run "$out/run"
cp -r "$store" "$out/translations"
find "$out/translations" -name '*.tmp*' -prune -exec rm -rf {} +
if [ -n "${GATES_DATA:-}" ]; then
  cp -r "$GATES_DATA" "$out/data"
else
  tools/gates_data.sh "$out/data" > /dev/null
fi
echo "== $out: $(du -sh "$out" | cut -f1) (translations $(du -sh "$out/translations" | cut -f1), data $(du -sh "$out/data" | cut -f1))"
