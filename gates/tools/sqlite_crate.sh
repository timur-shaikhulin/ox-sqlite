#!/bin/bash
# The crates (docs/safe.md): sqlite3.c translated with
# --lib into two packages side by side, as the ox-sqlite
# repository has them:
#   ox-sqlite    SQLite in safe Rust, its API from sqlite3.h as methods of
#                capi::Library (Level 1; it owns the library's memory)
#   ox-rusqlite  rusqlite's shape (Level 2) over ox-sqlite's capi, a crate
#                of its own (L2-SPLIT), depending on ox-sqlite by path and
#                exact version
# Each package checked, sequentially:
# 1. no C sources, no cc build-dep, no path dependencies but ox-rusqlite's
#    on ox-sqlite (CC=/bin/false)
# 2. no unsafe (F-NOUNSAFE): the root forbids unsafe_code, no Rust file of
#    the package (src, tests) has the keyword, the dependencies are its
#    allowed list (tools/sqlite_repo.py SAFE_DEPS)
# 3. cargo test --release --offline (ox-sqlite: crt + tests/safe_crate/sqlite3;
#    ox-rusqlite: tests/safe_crate/rusqlite; both: README doctests)
# 4. cargo package --list --offline --allow-dirty + licence + NOTICE-SQLITE
#    (ox-sqlite: + src/crt/*)
# 5. minimum Rust (RUST_MIN_VERSION) cargo test --release --offline
# 6. OTHER_TARGET refused with compile_error! (ox-rusqlite: ox-sqlite's)
# 7. docs (`cargo doc --no-deps`, README as front page); ox-rusqlite: also
#    rusqlite's feature names
# CRATE_CHECK_ONLY=1 (the gates' tier smoke): 1, 2 and `cargo check` of
# the packages and their tests, no code generation.
# CRATE_TRANSLATE_ONLY=1: the translation only, then stop; CRATE_REUSE=1:
# the checks on the translation already there (the gates translate first,
# so what reads the crates starts while the checks run).
# Output in build/sqlite/crate (SQLITE_CRATE: another): ox-sqlite/,
# ox-rusqlite/, package/ (READMEs and notice, made first), check/ (logs and
# the packaged copies), target/.
set -uo pipefail
cd "$(dirname "$0")/.."
. tools/env.sh
a=$WORK/sqlite/sqlite-amalgamation-$SQLITE_VERSION
out=$(realpath -m "${SQLITE_CRATE:-build/sqlite/crate}")
pkgs=(ox-sqlite ox-rusqlite)
meta=$out/package
check=$out/check
if [ -n "${CRATE_REUSE:-}" ] && [ -f "$out/ox-sqlite/src/lib.rs" ] && [ -f "$out/ox-rusqlite/src/lib.rs" ]; then
  rm -rf "$check"; mkdir -p "$check"
else
rm -rf "$out"
mkdir -p "$meta" "$check"
version=0.1.0+sqlite.$(sed -n 's/^#define SQLITE_VERSION *"\(.*\)"/\1/p' "$a/sqlite3.h")
python3 tools/sqlite_repo.py fill docs/crate/ox-sqlite.md "$meta/ox-sqlite.md"
python3 tools/sqlite_repo.py fill docs/crate/ox-rusqlite.md "$meta/ox-rusqlite.md"
# SQLite's notice: sqlite3.h's first comment (its public-domain dedication
# and blessing), kept with the translation
{ echo "ox-sqlite is a translation of SQLite $SQLITE_VERSION (https://sqlite.org) to Rust"
  echo "by cpp2rs, and ox-rusqlite is built on it. SQLite is in the public domain;"
  echo "its notice, from sqlite3.h:"
  echo
  sed -n '1,/^\*\*\*\*\*/p' "$a/sqlite3.h"; } > "$meta/NOTICE-SQLITE"
export CC=/bin/false CXX=/bin/false
v=${version#*+sqlite.}
tools/cpp2rs --no-build --lib --rules sqlite -o "$out/ox-sqlite" --name ox-sqlite \
  --package-version "$version" --package-license "MIT OR Apache-2.0" --package-rust-version "$RUST_MIN_VERSION" \
  --package-readme "$meta/ox-sqlite.md" \
  --package-meta "description = \"SQLite $v translated to safe Rust by cpp2rs, with SQLite's own API\"" \
  --package-meta 'repository = "https://github.com/timur-shaikhulin/ox-sqlite"' \
  --package-meta 'keywords = ["sqlite", "database", "sql", "safe", "translation"]' \
  --package-meta 'categories = ["database"]' \
  --package-file LICENSE-MIT=LICENSE-MIT --package-file LICENSE-APACHE=LICENSE-APACHE \
  --package-file "NOTICE-SQLITE=$meta/NOTICE-SQLITE" \
  --crate-tests tests/safe_crate/sqlite3 --crate-examples tests/safe_crate/examples/ox-sqlite \
  --level2-out "$out/ox-rusqlite" --level2-name ox-rusqlite --level2-readme "$meta/ox-rusqlite.md" \
  --level2-meta "description = \"rusqlite's API over SQLite $v translated to safe Rust by cpp2rs\"" \
  --level2-meta 'repository = "https://github.com/timur-shaikhulin/ox-sqlite"' \
  --level2-meta 'keywords = ["sqlite", "database", "sql", "safe", "rusqlite"]' \
  --level2-meta 'categories = ["database"]' \
  --level2-tests tests/safe_crate/rusqlite --level2-examples tests/safe_crate/examples/ox-rusqlite \
  --api-header "$a/sqlite3.h" "$a/sqlite3.c" -- -w "-I$a" $SQLITE_CRATE_OPTIONS || exit $?
fi
if [ -n "${CRATE_TRANSLATE_ONLY:-}" ]; then
  echo "== translated: $out (${pkgs[*]})"
  exit 0
fi

fail=0
n=0
pass() { echo "pass $*"; n=$((n + 1)); }
flunk() { echo "FAIL $*"; n=$((n + 1)); fail=$((fail + 1)); }

for p in "${pkgs[@]}"; do
  d=$out/$p
  # 1. no C sources, no cc, no path dependencies (ox-rusqlite: ox-sqlite's)
  csrc=$(find "$d/src" -name '*.c' -o -name '*.h' -o -name '*.cpp' | sed "s#^$d/##")
  paths=$(grep 'path = ' "$d/Cargo.toml" || true)
  want=""
  [ "$p" = ox-rusqlite ] && want=$(grep -x 'ox-sqlite = { version = "=[0-9.]*", path = "../ox-sqlite" }' "$d/Cargo.toml" || echo missing)
  if [ -z "$csrc" ] && ! grep -q '^cc = ' "$d/Cargo.toml" && [ "$paths" = "$want" ]; then
    pass "$p: no C (no C source, no cc build-dependency, no path dependencies${want:+ but the one on ox-sqlite}; CC=/bin/false)"
  else
    flunk "$p: no C: csrc=[$csrc] cc=[$(grep '^cc = ' "$d/Cargo.toml" || true)] path=[$paths]"
  fi

  # 2. no unsafe, the allowed dependencies, and file permissions
  mod_perm=644
  [ "$p" = ox-sqlite ] && mod_perm=$(stat -c '%a' "$d/src/crt/mod.rs" 2>/dev/null || echo missing)
  if python3 - "$d" "$p" <<'PY' > "$check/$p.unsafe.log" 2>&1 && [ "$mod_perm" = "644" ]; then
import os, re, sys

out, pkg = sys.argv[1:3]
src = os.path.join(out, "src")

def strip_comments_and_strings(s):
    res, i, n = [], 0, len(s)
    while i < n:
        c = s[i]
        if s.startswith("//", i):
            j = s.find("\n", i)
            i = n if j < 0 else j
            res.append(" ")
        elif s.startswith("/*", i):
            d, j = 1, i + 2
            while j < n and d:
                if s.startswith("/*", j):
                    d, j = d + 1, j + 2
                elif s.startswith("*/", j):
                    d, j = d - 1, j + 2
                else:
                    j += 1
            i = j
            res.append(" ")
        elif (c in ('"',) or (s[i:i+2] in ('b"', 'c"') and (i == 0 or not (s[i-1].isalnum() or s[i-1] == '_')))):
            j = i + (2 if c != '"' else 1)
            while j < n and s[j] != '"':
                j += 2 if s[j] == "\\" else 1
            i = j + 1
            res.append(" ")
        elif s[i:i+2] in ('r"', 'r#') or s[i:i+3] in ('br"', 'br#', 'cr"', 'cr#'):
            m = re.match(r'(?:b|c)?r(#*)"', s[i:])
            if m and (i == 0 or not (s[i-1].isalnum() or s[i-1] == '_')):
                hashes = m.group(1)
                j = s.find('"' + hashes, i + m.end())
                i = n if j < 0 else j + 1 + len(hashes)
                res.append(" ")
            else:
                res.append(c)
                i += 1
        elif c == "'" and i + 1 < n and (s[i+1] == '\\' or (i + 2 < n and s[i+2] == "'")):
            j = i + 1
            if s[j] == '\\':
                j = s.find("'", j + 2) + 1
            else:
                j += 2
            i = j
            res.append(" ")
        else:
            res.append(c)
            i += 1
    return "".join(res)

# no unsafe anywhere (F-NOUNSAFE, D39): the root forbids it, so nothing in
# the crate can allow it again; no Rust file of the package has the keyword
lib = open(os.path.join(src, "lib.rs")).read()
if not re.search(r"^#!\[forbid\(unsafe_code\)\]$", lib, re.M):
    sys.exit("lib.rs: the root does not say #![forbid(unsafe_code)]")
crt_files = ["crt/mod.rs", "crt/c.rs", "crt/fmt.rs", "crt/objects.rs", "crt/ops.rs", "crt/posix.rs"] \
    if pkg == "ox-sqlite" else []
for rel in crt_files:
    if not os.path.isfile(os.path.join(src, rel)):
        sys.exit(f"missing src/{rel}")
files = []
for top in ("src", "tests"):
    for d, dirs, fs in os.walk(os.path.join(out, top)):
        dirs[:] = sorted(x for x in dirs if x != "target")
        files += sorted(os.path.relpath(os.path.join(d, f), out) for f in fs if f.endswith(".rs"))
if os.path.isfile(os.path.join(out, "build.rs")):
    files.append("build.rs")
for rel in files:
    txt = open(os.path.join(out, rel)).read()
    cleaned = strip_comments_and_strings(txt)
    lvl = re.search(r"\b(allow|warn|deny|expect)\s*\(\s*unsafe_code\b", cleaned)
    if lvl:
        sys.exit(f"{rel}: {lvl.group(1)}(unsafe_code) under the root's forbid")
    if re.search(r"\bunsafe\b", cleaned):
        sys.exit(f"{rel} contains the keyword unsafe")
    if rel in ("src/crt/c.rs", "src/crt/fmt.rs", "src/crt/objects.rs", "src/crt/ops.rs", "src/crt/posix.rs") \
            and "crate::" in cleaned:
        sys.exit(f"{rel} still contains crate::")
print(f"{len(files)} Rust files without unsafe")

# the dependencies: the package's allowed list only (tools/sqlite_repo.py,
# SAFE_DEPS; ox-sqlite: the operating system, F-OS)
sys.path.insert(0, "tools")
from sqlite_repo import check_deps
err = check_deps(pkg, open(os.path.join(out, "Cargo.toml")).read())
if err:
    sys.exit(f"Cargo.toml: {err}")

# the runtime's OS layer is posix.rs over std, nix and jiff (F-OS): no
# module of the programs' (host.rs) or of the old OS calls (sys.rs)
if crt_files:
    extra = sorted(set(os.listdir(os.path.join(src, "crt"))) - {f[len("crt/"):] for f in crt_files})
    if extra:
        sys.exit(f"src/crt has files beyond the runtime's: {extra}")
PY
    pass "$p: no unsafe (the root forbids unsafe_code; $(head -1 "$check/$p.unsafe.log"); dependencies: the allowed list$([ "$p" = ox-sqlite ] && echo "; crt/mod.rs mode $mod_perm"))"
  else
    flunk "$p: no unsafe (crt/mod.rs mode $mod_perm): $(cat "$check/$p.unsafe.log")"
  fi
done

if [ -n "${CRATE_CHECK_ONLY:-}" ]; then
  for p in "${pkgs[@]}"; do
    if CARGO_TARGET_DIR=$out/target cargo check --tests --release $CARGO_OFFLINE --quiet --manifest-path "$out/$p/Cargo.toml" \
         > "$check/$p.check.log" 2>&1; then
      pass "$p: check (the crate and its tests: cargo check)"
    else
      flunk "$p: check (see $check/$p.check.log)"; tail -25 "$check/$p.check.log"
    fi
  done
  echo "== $((n - fail)) passed, $fail failed (checked only: $out)"
  [ "$fail" -eq 0 ]; exit
fi

# 3. tests (current rustc; one target folder: ox-rusqlite reuses ox-sqlite's build)
for p in "${pkgs[@]}"; do
  if CARGO_TARGET_DIR=$out/target cargo test --release $CARGO_OFFLINE --quiet --manifest-path "$out/$p/Cargo.toml" > "$check/$p.test.log" 2>&1; then
    pass "$p: tests ($(grep -E '^test result' "$check/$p.test.log" | awk '{ s += $4 } END { print s }') passed)"
  else
    flunk "$p: tests (see $check/$p.test.log)"; tail -25 "$check/$p.test.log"
  fi
  rm -f "$out/$p/Cargo.lock"
done

# 3b. the cookbook (U-COOK): every example runs
for p in "${pkgs[@]}"; do
  ok=0 bad=""
  for e in "$out/$p"/examples/*.rs; do
    x=$(basename "$e" .rs)
    if CARGO_TARGET_DIR=$out/target cargo run --release $CARGO_OFFLINE --quiet --manifest-path "$out/$p/Cargo.toml" --example "$x" \
        >> "$check/$p.examples.log" 2>&1; then
      ok=$((ok + 1))
    else
      bad="$bad $x"
    fi
  done
  rm -f "$out/$p/Cargo.lock"
  if [ -z "$bad" ] && [ "$ok" -gt 0 ]; then
    pass "$p: examples ($ok run)"
  else
    flunk "$p: examples (failed:$bad; see $check/$p.examples.log)"; tail -25 "$check/$p.examples.log"
  fi
done

# Stage clean package copies (only packaged crate files) for steps 4-7,
# side by side as in the repository (ox-rusqlite's path dependency).
for p in "${pkgs[@]}"; do
  mkdir -p "$check/pkg/$p"
  for item in Cargo.toml README.md LICENSE-MIT LICENSE-APACHE NOTICE-SQLITE src tests examples; do
    cp -r "$out/$p/$item" "$check/pkg/$p/$item"
  done
done

for p in "${pkgs[@]}"; do
  pd=$check/pkg/$p
  # 4. cargo package --list + licence + NOTICE-SQLITE (+ the folded crt files)
  ( cd "$pd" && cargo package --list $CARGO_OFFLINE --allow-dirty > "$check/$p.package-list.txt" 2>"$check/$p.package-list.err" )
  list_rc=$?
  rm -f "$pd/Cargo.lock"
  lic=$(sed -n 's/^license = "\(.*\)"$/\1/p' "$pd/Cargo.toml")
  files="LICENSE-MIT LICENSE-APACHE NOTICE-SQLITE README.md src/lib.rs"
  [ "$p" = ox-sqlite ] && files="$files src/api_consts.rs src/crt/mod.rs src/crt/c.rs src/crt/fmt.rs src/crt/objects.rs src/crt/ops.rs src/crt/posix.rs"
  nofile=$(for f in $files; do grep -qx "$f" "$check/$p.package-list.txt" || echo "$f"; done)
  if [ $list_rc -eq 0 ] && [ "$lic" = "MIT OR Apache-2.0" ] && [ -z "$nofile" ] &&
     grep -q 'May you do good and not evil' "$pd/NOTICE-SQLITE"; then
    pass "$p: package & licence ($lic; $(wc -l < "$check/$p.package-list.txt") files packaged incl. LICENSE-MIT, LICENSE-APACHE, NOTICE-SQLITE$([ "$p" = ox-sqlite ] && echo ", src/crt/*"))"
  else
    flunk "$p: package & licence: list_rc=$list_rc license='$lic'; missing=[$nofile] (see $check/$p.package-list.err)"
    tail -10 "$check/$p.package-list.err" 2>/dev/null
  fi

  # 5. minimum Rust (RUST_MIN_VERSION)
  rv=$(sed -n 's/^rust-version = "\(.*\)"$/\1/p' "$pd/Cargo.toml")
  ( cd "$pd" && CARGO_TARGET_DIR=$check/min-target \
      cargo "+$RUST_MIN_VERSION" test --release $CARGO_OFFLINE --quiet > "$check/$p.test.min.log" 2>&1 )
  min_rc=$?
  rm -f "$pd/Cargo.lock"
  if [ "$rv" = "$RUST_MIN_VERSION" ] && [ "$min_rc" = 0 ]; then
    pass "$p: minimum Rust (rust-version $rv; tests pass with rustc $(rustup run "$RUST_MIN_VERSION" rustc --version | cut -d' ' -f2): $(grep -E '^test result' "$check/$p.test.min.log" | awk '{ s += $4 } END { print s }') passed)"
  else
    flunk "$p: minimum Rust: rust-version '$rv', lock $RUST_MIN_VERSION; tests exit $min_rc (see $check/$p.test.min.log)"
    tail -25 "$check/$p.test.min.log" 2>/dev/null
  fi

  # 6. other target (OTHER_TARGET refused by compile_error!)
  ( cd "$pd" && CARGO_TARGET_DIR=$check/other-target \
      cargo check --lib $CARGO_OFFLINE --quiet --target "$OTHER_TARGET" > "$check/$p.check.other.log" 2>&1 )
  other_rc=$?
  rm -f "$pd/Cargo.lock"
  first=$(grep -m1 '^error' "$check/$p.check.other.log" || true)
  if [ "$other_rc" != 0 ] && grep -q 'it cannot be built for another target' <<< "$first"; then
    pass "$p: other target ($OTHER_TARGET refused: ${first:0:80}...)"
  else
    flunk "$p: other target: $OTHER_TARGET exit $other_rc, first error: [$first] (see $check/$p.check.other.log)"
    tail -15 "$check/$p.check.other.log" 2>/dev/null
  fi

  # 7. documentation (cargo doc --no-deps) + ox-rusqlite: rusqlite's feature names
  ( cd "$pd" && CARGO_TARGET_DIR=$check/doc-target \
      cargo doc --no-deps --quiet $CARGO_OFFLINE > "$check/$p.doc.log" 2>&1 )
  doc_rc=$?
  rm -f "$pd/Cargo.lock"
  feat_rc=0 feats=""
  if [ "$p" = ox-rusqlite ]; then
    feats=bundled-full,session,preupdate_hook,cache
    ( cd "$pd" && CARGO_TARGET_DIR=$check/feat-target \
        cargo check --lib $CARGO_OFFLINE --quiet --features "$feats" > "$check/$p.feat.log" 2>&1 )
    feat_rc=$?
    rm -f "$pd/Cargo.lock"
  fi
  if [ "$doc_rc" -eq 0 ] && grep -q 'translated to safe Rust' "$check/doc-target/doc/${p//-/_}/index.html" && [ "$feat_rc" -eq 0 ]; then
    pass "$p: documentation${feats:+ & features} (cargo doc --no-deps OK; README front page${feats:+; $feats OK})"
  else
    flunk "$p: documentation${feats:+ & features}: doc_rc=$doc_rc feat_rc=$feat_rc (see $check/$p.doc.log${feats:+, $check/$p.feat.log})"
    tail -10 "$check/$p.doc.log" ${feats:+"$check/$p.feat.log"} 2>/dev/null
  fi
done

echo "== $((n - fail)) passed, $fail failed ($out: ${pkgs[*]}, $(du -sh --exclude=target "$check/pkg" | cut -f1))"
[ "$fail" -eq 0 ]
