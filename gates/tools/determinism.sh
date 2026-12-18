#!/bin/bash
# Determinism: SQLite translated twice, both at once, nothing built; the
# two translations must be byte-identical, every file the translator
# writes. Twice each:
#   shell  the SQLite shell (sqlite3.c + shell.c) as a program, with the
#          features of SQLite's own configure and the common extensions
#   pkg    the crates: ox-sqlite (Level 1, crt inside) and ox-rusqlite
# Needs tools/fetch.sh to have fetched the sources.
# DET_OUT: another output folder (default build/determinism).
cd "$(dirname "$0")/.."
. tools/env.sh
out=$(realpath -m "${DET_OUT:-build/determinism}")
mkdir -p "$out"
a=$WORK/sqlite/sqlite-amalgamation-$SQLITE_VERSION
features=(-DSQLITE_ENABLE_MATH_FUNCTIONS -DSQLITE_ENABLE_PERCENTILE -DSQLITE_ENABLE_FTS4 -DSQLITE_ENABLE_FTS5
  -DSQLITE_ENABLE_RTREE -DSQLITE_ENABLE_GEOPOLY -DSQLITE_ENABLE_SESSION -DSQLITE_ENABLE_PREUPDATE_HOOK
  -DSQLITE_ENABLE_DBPAGE_VTAB -DSQLITE_ENABLE_DBSTAT_VTAB -DSQLITE_ENABLE_STMTVTAB -DSQLITE_ENABLE_BYTECODE_VTAB
  -DSQLITE_ENABLE_EXPLAIN_COMMENTS -DSQLITE_ENABLE_STAT4 -DSQLITE_SOUNDEX $SQLITE_SAFE_OPTIONS)
sqlite_ver=$(sed -n 's/^#define SQLITE_VERSION *"\(.*\)"/\1/p' "$a/sqlite3.h")
for k in 1 2; do
  rm -rf "$out/shell.$k" "$out/pkg.$k"
  tools/cpp2rs -o "$out/shell.$k" --name sqlite3 --c -l m --rules sqlite --no-build "$a/sqlite3.c" "$a/shell.c" \
    -- -w "-I$a" "${features[@]}" > "$out/shell.$k.log" 2>&1 &
  tools/cpp2rs --no-build --lib --rules sqlite -o "$out/pkg.$k/ox-sqlite" --name ox-sqlite \
    --package-version "0.1.0+sqlite.$sqlite_ver" --package-license "MIT OR Apache-2.0" \
    --package-rust-version "$RUST_MIN_VERSION" --level2-out "$out/pkg.$k/ox-rusqlite" \
    --api-header "$a/sqlite3.h" "$a/sqlite3.c" \
    -- -w "-I$a" $SQLITE_CRATE_OPTIONS > "$out/pkg.$k.log" 2>&1 &
done
wait
fail=0
n=$(find "$out/shell.1" -type f | wc -l)
if [ "$n" -gt 0 ] && [ -d "$out/shell.1/src" ] && diff -rq "$out/shell.1" "$out/shell.2" > "$out/shell.diff" 2>&1; then
  echo "same shell ($n files, $(cat "$out/shell.1"/src/*.rs | wc -l) lines of Rust)"
else
  echo "DIFFERENT shell"; head -5 "$out/shell.diff" "$out/shell.1.log" "$out/shell.2.log" 2>/dev/null
  fail=$((fail + 1))
fi
s=$out/pkg.1
n=$(find "$s/ox-sqlite/src" "$s/ox-rusqlite/src" -type f 2>/dev/null | wc -l)
if [ "$n" -gt 0 ] && [ -s "$s/ox-sqlite/src/lib.rs" ] && [ -s "$s/ox-sqlite/src/crt/mod.rs" ] &&
   [ -s "$s/ox-rusqlite/src/lib.rs" ] && diff -rq "$s" "$out/pkg.2" > "$out/pkg.diff" 2>&1; then
  echo "same crates (ox-sqlite and ox-rusqlite: $n source files, $(cat "$s"/*/src/*.rs "$s"/ox-sqlite/src/crt/*.rs | wc -l) lines of Rust)"
else
  echo "DIFFERENT crates"; head -5 "$out/pkg.diff" "$out/pkg.1.log" "$out/pkg.2.log" 2>/dev/null
  fail=$((fail + 1))
fi
echo "== $((2 - fail)) passed, $fail failed"
[ $fail -eq 0 ]
