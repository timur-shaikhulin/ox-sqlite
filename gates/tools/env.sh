# Common settings for the scripts (sourced). Everything that influences the
# generated code or the binaries is fixed here or in toolchain.lock.
CPP2RS=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
. "$CPP2RS/toolchain.lock"
# Where the toolchain and SQLite live (tools/bootstrap.sh puts them there):
# $WORK/llvm/{llvm-latest,build-latest}, $WORK/sqlite.
WORK=${CPP2RS_WORK:-$(dirname "$CPP2RS")}
LLVM_ROOT=$WORK/llvm
export CPP2RS WORK LLVM_ROOT
# The pinned CMake (tools/bootstrap.sh puts it there), ahead of the system's.
CMAKE_DIR=$LLVM_ROOT/tools/cmake-$CMAKE_VERSION-linux-x86_64/bin
[ -d "$CMAKE_DIR" ] && case ":$PATH:" in *":$CMAKE_DIR:"*) ;; *) PATH=$CMAKE_DIR:$PATH;; esac
export PATH
# The LLVM sources (the pinned commit with cpp2rs's patch, or the branch
# cpp2rs-rust) and their build; CPP2RS_LLVM_SRC, CPP2RS_LLVM_BUILD: others.
LLVM_SRC=${CPP2RS_LLVM_SRC:-$LLVM_ROOT/llvm-latest}
LLVM_BUILD=${CPP2RS_LLVM_BUILD:-$LLVM_ROOT/build-latest}
export LLVM_SRC LLVM_BUILD
# The commit LLVM_COMMIT is in the sources at $1 (default HEAD): upstream's
# own commit, or its snapshot without history ("LLVM main at <commit>", the
# branch's repository's `main`; tools/llvm_rebase.sh). Prints it; fails if
# $1 is on neither.
llvm_base() {
  local at=${1:-HEAD} s
  if git -C "$LLVM_SRC" merge-base --is-ancestor "$LLVM_COMMIT" "$at" 2>/dev/null; then
    echo "$LLVM_COMMIT"; return 0
  fi
  s=$(git -C "$LLVM_SRC" log -n1 --format=%H --grep="^LLVM main at $LLVM_COMMIT\$" "$at" 2>/dev/null)
  [ -n "$s" ] && echo "$s"
}
# CPP2RS_CLANG_C, CPP2RS_LIBCLANG: another clang's (the gates replaying the
# translation store build their C with the machine's own: docs/ci-gates.md)
CLANG_C=${CPP2RS_CLANG_C:-$LLVM_BUILD/bin/clang}
# the translator (clang/tools/cir-rust); CPP2RS_CIR_RUST: another build of it
# (tools/gates.sh tests a snapshot while the build changes)
export CIR_RUST=${CPP2RS_CIR_RUST:-$LLVM_BUILD/bin/cir-rust}
# bindgen (tools/bootstrap.sh) with the pinned LLVM's libclang: a packaged
# library's declarations from its public header (tools/cpp2rs --package)
BINDGEN=$WORK/tools/bindgen-$BINDGEN_VERSION/bin/bindgen
export LIBCLANG_PATH=${CPP2RS_LIBCLANG:-$LLVM_BUILD/lib}
PY=python3
# SQLite's compile-time options for the crates (sqlite.options: one
# configuration, docs/backlog.md D7), for every script that translates
# SQLite: SQLITE_CRATE_OPTIONS, the safe engine's own among them (the file's
# last section, D50), which are also SQLITE_SAFE_OPTIONS alone (for a script
# with options of its own: fuzzcheck's, the shell's).
SQLITE_SAFE_OPTIONS=$(sed -n '/^# safe engine only/,$p' "$CPP2RS/sqlite.options" | grep -v '^#' | tr '\n' ' ')
SQLITE_CRATE_OPTIONS="$(sed '/^# safe engine only/,$d' "$CPP2RS/sqlite.options" | grep -v '^#' | tr '\n' ' ') $SQLITE_SAFE_OPTIONS"
# Reproducible inputs: no absolute paths in __FILE__ or debug info, a fixed
# __DATE__/__TIME__, a fixed baseline CPU on both sides.
export SOURCE_DATE_EPOCH=0
# Cargo offline (the dependencies this machine has fetched before): the
# gates' builds take nothing new from crates.io. CPP2RS_CARGO_OFFLINE=
# (empty): online, for a machine that has fetched nothing yet (the generated
# repository's gates/run)
export CARGO_OFFLINE=${CPP2RS_CARGO_OFFLINE---offline}
# every rustc under one memory budget the user's processes share: tests use
# the whole machine at once, a large build waits until its memory fits
# (tools/rustc_mem.py; CLAUDE.md "Shard everything")
export RUSTC_WRAPPER=$CPP2RS/tools/rustc_mem.py
export PYTHONHASHSEED=0
# The GCC installation the lock names (its start files and libgcc), not
# whichever is newest on the machine.
GCC_INSTALL_DIR=/usr/lib/gcc/x86_64-linux-gnu/${GCC_VERSION%%.*}
CXXFLAGS_FIXED="-march=$TARGET_CPU -ffile-prefix-map=$WORK/=/ --gcc-install-dir=$GCC_INSTALL_DIR"
# -cir-cpp2rs-info: CIRGen records how the source was written (names,
# declared types, enumerators, macros) for cir-rust.
CIRFLAGS="-fclangir -emit-cir -mmlir -mlir-print-op-generic -mllvm -cir-cpp2rs-info"
# -cir-cpp2rs-safe: the classifier's facts on the CIR (allocators,
# deallocators, constant tables), which cir-rust reads.
CIRFLAGS="$CIRFLAGS -mllvm -cir-cpp2rs-safe"
# glibc's <ctype.h> as functions (isspace(c), not a lookup in the table
# __ctype_b_loc() returns), which crt's C library has; same results.
CIRFLAGS_C="-D__NO_CTYPE"
# rustc's allocator (jemalloc) returns freed pages to the OS after a delay;
# on large crates (SQLite: 50 MB of Rust) it then faults them back in all
# the time and spends 90% of its time in the kernel (18 min instead of 1).
# Never purging fixes that; it changes nothing in what rustc produces.
export MALLOC_CONF=dirty_decay_ms:-1,muzzy_decay_ms:-1

