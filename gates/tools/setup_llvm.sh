#!/bin/bash
# Fetch and build the pinned toolchain from toolchain.lock: LLVM with ClangIR,
# cpp2rs's clang patch (ClangIR fixes, CIRGen source info, the cir-rust
# translator; branch cpp2rs-rust).
# Usage: tools/setup_llvm.sh   (into $CPP2RS_WORK/llvm, default: the repo's
# parent dir: sources llvm-latest, build build-latest; tools/env.sh)
# An existing checkout that already holds the patch (a development
# checkout of the branch) is left as it is and only built.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
. "$here/tools/env.sh"
src=$LLVM_SRC
if [ ! -e "$src/.git" ]; then      # (a worktree's .git is a file)
  mkdir -p "$src" && git -C "$src" init -q && git -C "$src" remote add origin https://github.com/llvm/llvm-project
fi
# (HEAD is the pinned commit, or a branch on top of it or of its snapshot:
# a checkout of the branch's repository, tools/llvm_rebase.sh)
if ! llvm_base > /dev/null; then
  git -C "$src" fetch --depth 1 origin "$LLVM_COMMIT"
  git -C "$src" checkout -q FETCH_HEAD
fi
# Patches, idempotently.
for p in $LLVM_PATCHES; do
  git -C "$src" apply --check "$here/patches/$p" 2>/dev/null && git -C "$src" apply "$here/patches/$p"
done
mkdir -p "$LLVM_BUILD"
cd "$LLVM_BUILD"
[ -f build.ninja ] || cmake -G Ninja "$src/llvm" \
  -DCMAKE_BUILD_TYPE=Release -DLLVM_ENABLE_PROJECTS="clang;mlir" -DCLANG_ENABLE_CIR=ON \
  -DLLVM_TARGETS_TO_BUILD=X86 -DLLVM_ENABLE_ASSERTIONS=OFF \
  -DCMAKE_C_COMPILER=clang -DCMAKE_CXX_COMPILER=clang++ -DLLVM_USE_LINKER=lld \
  -DLLVM_PARALLEL_LINK_JOBS=1 -DLLVM_INCLUDE_TESTS=OFF -DLLVM_INCLUDE_BENCHMARKS=OFF \
  -DLLVM_INCLUDE_EXAMPLES=OFF -DMLIR_INCLUDE_TESTS=OFF -DCLANG_INCLUDE_TESTS=OFF \
  -DLLVM_ENABLE_ZSTD=OFF -DLLVM_ENABLE_LIBXML2=OFF \
  -DCPP2RS_RULES_DIR="$here/rules"     # the libraries' rules, compiled into clang and cir-rust
# FileCheck, not: the lit gate (rules/; bin/llvm-lit is written by CMake);
# libclang: bindgen's
ninja clang cir-rust FileCheck not libclang
