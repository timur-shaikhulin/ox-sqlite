#!/bin/bash
# Set up a fresh Ubuntu 24.04 x86-64 machine for cpp2rs, everything at the
# versions in toolchain.lock:
#   system packages, rustc, LLVM+ClangIR (+ cpp2rs's clang patch: CIRGen info, cir-rust),
#   bindgen. SQLite, sqllogictest and rusqlite come with tools/fetch.sh.
# Work directory: $CPP2RS_WORK, default the directory containing this repo.
# Takes ~1 h on 8 cores (LLVM). Safe to re-run: finished steps are skipped.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
. "$here/tools/env.sh"
echo "== work directory: $WORK"
SUDO=; [ "$(id -u)" = 0 ] || SUDO=sudo

echo "== 1. system packages"
# (non-interactive: no package's dialog, e.g. needrestart's, may wait for input)
export DEBIAN_FRONTEND=noninteractive NEEDRESTART_MODE=l
$SUDO -E apt-get update -q
$SUDO -E apt-get install -y -q build-essential git cmake ninja-build python3 python3-yaml clang lld \
  libstdc++-14-dev gdb curl zlib1g-dev unzip tcl8.6-dev fossil
# (libstdc++-14-dev: building LLVM; tcl8.6-dev: SQLite's TCL tests over the
# safe API, tools/safe_tcl_eval.sh; fossil: sqllogictest's repository)

echo "== 2. rustc $RUSTC_VERSION"
if ! command -v rustup > /dev/null; then
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain "$RUSTC_VERSION"
  . "$HOME/.cargo/env"
fi
rustup toolchain install "$RUSTC_VERSION" --profile minimal --component rustfmt   # rustfmt: bindgen's output
rustup default "$RUSTC_VERSION"
rustup toolchain install "$RUST_MIN_VERSION" --profile minimal   # the crates' minimum (gate crate)
rustup target add "$OTHER_TARGET" --toolchain "$RUSTC_VERSION"     # a target the crates refuse (gate crate)

echo "== 3. CMake $CMAKE_VERSION (LLVM needs a newer one than the distribution's)"
if [ ! -x "$CMAKE_DIR/cmake" ]; then
  tmp=$(mktemp -d)
  base=https://github.com/Kitware/CMake/releases/download/v$CMAKE_VERSION
  curl -sSfL -o "$tmp/cmake.tar.gz" "$base/cmake-$CMAKE_VERSION-linux-x86_64.tar.gz"
  curl -sSfL -o "$tmp/sums.txt" "$base/cmake-$CMAKE_VERSION-SHA-256.txt"
  (cd "$tmp" && grep "linux-x86_64.tar.gz" sums.txt | sed "s/cmake-$CMAKE_VERSION-linux-x86_64.tar.gz/cmake.tar.gz/" | sha256sum -c -)
  mkdir -p "$LLVM_ROOT/tools" && tar -xzf "$tmp/cmake.tar.gz" -C "$LLVM_ROOT/tools" && rm -rf "$tmp"
  . "$here/tools/env.sh"
fi
cmake --version | head -1

echo "== 4. LLVM + ClangIR (long)"
"$here/tools/setup_llvm.sh"
echo "== 4b. bindgen-cli $BINDGEN_VERSION (a packaged library's declarations; the pinned LLVM's libclang)"
[ -x "$BINDGEN" ] || cargo install bindgen-cli --version "$BINDGEN_VERSION" --locked --root "$(dirname "$(dirname "$BINDGEN")")"

echo "== 5. check"
"$here/tools/check_toolchain.sh" || echo "(mismatches above: results may differ from the recorded ones)"
echo "== done. Try: tools/fetch.sh && python3 tools/gates.py --tier smoke"
