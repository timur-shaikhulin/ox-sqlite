#!/bin/bash
# The comparison of SQLite-compatible engines (docs/history/compare-2026-12.md):
# SQLite's C (the baseline), ox-sqlite (this project's translation), Turso,
# FrankenSQLite (fsqlite) and graphitesql, each at a pinned commit, on two
# benchmarks: speedtest1's `main` test set (SQLite's own benchmark) and the
# 22 TPC-H queries at scale factor 1 (Turso's). Every engine runs the same
# Rust program (libs/sqlite/compare/sqlbench) through its own Rust API.
#
#   libs/sqlite/compare/compare.sh fetch   the TPC-H database (1.25 GB, checked)
#   libs/sqlite/compare/compare.sh build   the five builds of sqlbench (and SQLite's own speedtest1)
#   libs/sqlite/compare/compare.sh run     the benchmarks, alone, pinned to one CPU
#   libs/sqlite/compare/compare.sh all     the three
#
# Needs: core/bootstrap.sh's toolchain, core/fetch.sh's SQLite, the
# crates ox-sqlite and ox-rusqlite (OX_CRATE: their folder, default the last
# gates run's; core/crate.sh makes them), network for cargo.
# COMPARE_OUT: the output folder (default build/compare); RUNS (default 3);
# SIZE: speedtest1's --size (default 50); CPU (default 2); TIMEOUT: seconds
# per TPC-H query run (default 300; a run over 60 s is not repeated); ENGINES: a subset (default all five).
set -euo pipefail
cd "$(dirname "$0")/../.."
. core/env.sh
out=$(realpath -m "${COMPARE_OUT:-build/compare}")
runs=${RUNS:-3} size=${SIZE:-50} cpu=${CPU:-2} tmo=${TIMEOUT:-300}
engines=${ENGINES:-"c ox turso fsqlite graphite"}
ox=$(realpath -m "${OX_CRATE:-build/gates/latest/crate}")
a=$WORK/sqlite/sqlite-amalgamation-$SQLITE_VERSION
tsrc=$WORK/sqlite/sqlite-src-$SQLITE_VERSION
tpch=$WORK/compare/TPC-H.db
TPCH_URL=https://github.com/lovasoa/TPCH-sqlite/releases/download/v1.0/TPC-H.db
TPCH_SHA256=be2a81a548d930ae8c7a9eb427c44f73e2a753d53ffb16bb2a13f89ec8eb8bc8
TURSO_REV=fec4b6488b074835df33127074fba042c2d93e5d          # tursodatabase/turso
FSQLITE_REV=5031869c5c4a826130b9632a3eaa7d48b476819a        # Dicklesworthstone/frankensqlite
GRAPHITE_REV=52029722079b5c9d2989b2bde21b0bd32a752fba       # KarpelesLab/graphitesql

fetch() {
  mkdir -p "$(dirname "$tpch")"
  if ! echo "$TPCH_SHA256  $tpch" | sha256sum -c --quiet 2> /dev/null; then
    curl -sSfL -A oxlift -o "$tpch.part" "$TPCH_URL"
    echo "$TPCH_SHA256  $tpch.part" | sha256sum -c --quiet
    mv "$tpch.part" "$tpch"
  fi
  echo "== TPC-H.db: $tpch (checked)"
}

dep() {   # the [dependencies] line of engine $1
  case $1 in
    c) echo 'rusqlite = { version = "=0.44.0", default-features = false, features = ["cache"] }' ;;
    ox) echo "ox-rusqlite = { path = \"$ox/ox-rusqlite\", features = [\"cache\"] }" ;;
    turso) echo "turso = { git = \"https://github.com/tursodatabase/turso\", rev = \"$TURSO_REV\" }
tokio = { version = \"1\", features = [\"rt\"] }" ;;
    fsqlite) echo "fsqlite = { git = \"https://github.com/Dicklesworthstone/frankensqlite\", rev = \"$FSQLITE_REV\" }" ;;
    graphite) echo "graphitesql = { git = \"https://github.com/KarpelesLab/graphitesql\", rev = \"$GRAPHITE_REV\" }" ;;
  esac
}

build() {
  mkdir -p "$out/bin"
  # SQLite's C: the amalgamation by the pinned clang at -O2 with the crates'
  # options (libs/sqlite/options: ox-sqlite is translated with the same)
  # shellcheck disable=SC2086
  "$CLANG_C" -O2 $CXXFLAGS_FIXED $SQLITE_CRATE_OPTIONS -c "$a/sqlite3.c" -o "$out/sqlite3.o"
  ar rcs "$out/libsqlite3.a" "$out/sqlite3.o"
  # SQLite's own speedtest1 on the same library: the port's reference
  # shellcheck disable=SC2086
  "$CLANG_C" -O2 $CXXFLAGS_FIXED $SQLITE_CRATE_OPTIONS -I"$a" "$tsrc/test/speedtest1.c" "$out/libsqlite3.a" \
    -lm -lpthread -o "$out/bin/speedtest1-c-original"
  for e in $engines; do
    d=$out/build/$e
    mkdir -p "$d"
    rm -rf "$d/src"; cp -r libs/sqlite/compare/sqlbench/src "$d/src"
    cat > "$d/Cargo.toml" <<TOML
[package]
name = "sqlbench"
version = "0.0.0"
edition = "2021"
publish = false

[features]
default = ["e_$e"]
e_c = []
e_ox = []
e_turso = []
e_fsqlite = []
e_graphite = []

[dependencies]
$(dep "$e")

[profile.release]
opt-level = 3
codegen-units = 1
lto = "fat"
panic = "abort"
TOML
    echo "== build $e (log: $d/build.log)"
    ( cd "$d" && SQLBENCH_ENGINE=$e SQLITE3_LIB_DIR=$out SQLITE3_STATIC=1 \
        OXLIFT_CARGO_OFFLINE= cargo build --release > build.log 2>&1 ) ||
      { echo "compare.sh: the build of $e failed ($d/build.log)"; tail -5 "$d/build.log"; exit 1; }
    cp "$d/target/release/sqlbench" "$out/bin/sqlbench-$e"
    ( cd "$d" && cargo tree -e normal --depth 1 2>/dev/null | head -3 ) > "$out/bin/sqlbench-$e.deps"
  done
  echo "== built: $out/bin"
}

pin() { taskset -c "$cpu" "$@"; }

run() {
  mkdir -p "$out/results"
  r=$out/results
  {
    echo "machine: $(lscpu | sed -n 's/^Model name: *//p'), $(nproc) CPUs, $(free -g | awk '/Mem:/{print $2}') GB; $(uname -sr)"
    echo "rustc: $(rustc -V); clang: $("$CLANG_C" --version | head -1)"
    echo "runs $runs, speedtest1 --size $size, cpu $cpu, TPC-H timeout ${tmo}s"
    echo "oxlift: $(git rev-parse HEAD); translator: $(git -C "$LLVM_SRC" rev-parse HEAD)"
  } > "$r/env.txt"
  # 1. speedtest1, main, in memory (--verify: the result hash)
  for k in $(seq "$runs"); do
    pin "$out/bin/speedtest1-c-original" --testset main --size "$size" --memdb --verify > "$r/speedtest1.c-original.$k.txt" 2>&1 || true
    for e in $engines; do
      skip=""
      for _ in 1 2 3 4 5 6 7 8; do     # a test an engine fails is skipped, and named
        f=$r/speedtest1.$e.$k.txt
        if pin "$out/bin/sqlbench-$e" speedtest1 --size "$size" --memdb --verify ${skip:+--skip "$skip"} > "$f" 2> "$f.err"; then
          break
        fi
        t=$(grep -o "^test [0-9]*" "$f.err" | head -1 | cut -d' ' -f2)
        [ -n "$t" ] || { t=$(grep -oE "^ *[0-9]+ - " "$f" | tail -1 | tr -dc 0-9); }
        [ -n "$t" ] || break
        skip=${skip:+$skip,}$t
        echo "$e: speedtest1 test $t failed: $(head -c 300 "$f.err" | tr '\n' ' ')" >> "$r/failures.txt"
      done
    done
  done
  # 2. TPC-H, the 22 queries, read-only on the same file
  for q in $(seq 22); do
    for e in $engines; do
      for k in $(seq "$runs"); do
        f=$r/tpch.$e.q$q.$k.txt
        timeout "$tmo" taskset -c "$cpu" "$out/bin/sqlbench-$e" query "$tpch" libs/sqlite/compare/tpch/$q.sql > "$f" 2>&1 ||
          { [ -s "$f" ] || echo "error timeout or crash (exit $?)" > "$f"; }
        grep -q "^ok" "$f" || break     # a failure is not repeated
        awk '{exit !($2 > 60)}' "$f" && break   # a run over a minute is not repeated
      done
    done
  done
  rows_check
  python3 libs/sqlite/compare/report.py "$r" > "$r/report.md"
  echo "== results: $r/report.md"
}

# speedtest1's result rows of each engine against C's, in order and as
# sorted multisets (a query without ORDER BY may return its rows in any order)
rows_check() {
  r=$out/results
  : > "$r/rows.txt"
  pin "$out/bin/sqlbench-c" speedtest1 --size "$size" --memdb --output "$r/rows.c.out" > /dev/null 2>&1 || true
  for e in $engines; do
    [ "$e" = c ] && continue
    skip=$(sed -n "s/^$e: speedtest1 test \([0-9]*\) failed.*/\1/p" "$r/failures.txt" 2>/dev/null | sort -u | paste -sd,)
    if [ -n "$skip" ]; then
      echo "$e: not compared (tests $skip skipped)" >> "$r/rows.txt"; continue
    fi
    pin "$out/bin/sqlbench-$e" speedtest1 --size "$size" --memdb --output "$r/rows.$e.out" > /dev/null 2>&1 || true
    if cmp -s "$r/rows.c.out" "$r/rows.$e.out"; then echo "$e: same rows, same order" >> "$r/rows.txt"
    elif cmp -s <(sort "$r/rows.c.out") <(sort "$r/rows.$e.out"); then echo "$e: same rows, another order" >> "$r/rows.txt"
    else echo "$e: different rows" >> "$r/rows.txt"; fi
  done
  rm -f "$r"/rows.*.out
}

case ${1:-all} in
  fetch) fetch ;;
  build) build ;;
  run) run ;;
  rows) rows_check; python3 libs/sqlite/compare/report.py "$out/results" > "$out/results/report.md" ;;
  all) fetch; build; run ;;
  *) echo "usage: compare.sh fetch|build|run|all"; exit 2 ;;
esac
