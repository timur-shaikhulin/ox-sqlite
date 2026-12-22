# Changelog

What changed in this repository. Each merged change adds a line to
"Unreleased"; a release of the crates closes that part under its version.
Merging into `main` is not a release: a release is its own pull request,
approved by the owner.

The crates' versions name the SQLite they hold: `0.1.0+sqlite.3.55.0` is
SQLite 3.55.0.

## Unreleased


- The repository has a new layout: one input (`oxlift.toml`), the
  translation in `crates/`, the platform checks in `platform/`, the
  measured state in `reports/`; the READMEs, `docs/` and `examples/` are
  written by hand. CI translates SQLite again and fails if `crates/`
  differs by a byte.
- The crates' READMEs are the repository's own (`README.md`,
  `docs/ox-rusqlite.md`); the examples moved from each crate into
  `examples/`.
- Translated again: oxlift 0.2.0. One call can use much more memory (a new
  connection failed with "out of memory" from about 55 MiB: #15), and a
  parameter there is no memory for is the error `SQLITE_NOMEM`, not a
  panic (#16).

## Before the new layout

Entries of the time when every file here was generated and each merge was
a version; each compares a version with the one before it.

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `11d4c4870a`, translator `d4df301efe` (the previous version: oxlift `fcec7b5993`, translator `d4df301efe`).
- Changes in oxlift:
  - Licences stay; attribution is asked for: NOTICE, the generated files' header, CITATION.cff, CONTRIBUTING.md (D68)
  - Only the essential documents here; the published gates' tree carries NOTICE

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `fcec7b5993`, translator `d4df301efe` (the previous version: oxlift `cb6d745d3c`, translator `3302f141b5`).
- Changes in oxlift:
  - oxlift: C libraries into safe Rust crates
- Changes in the translator:
  - The logo is back: the Shift logo's files and the README's header
  - ir-rust: its header points at oxlift's docs/safe.md

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `cb6d745d3c`, translator `3302f141b5` (the previous version: oxlift `28cb9e08f2`, translator `db625c29c2`).
- Changes in oxlift:
  - Add Shift logo assets, ox-sqlite template wiring, and sync LLVM patch
  - The old plan's item codes and the word "backlog" are out of the code, tests, reports and documents
  - The patch is the LLVM branch's diff again (6d71fa0123)
  - The release design, as the owner decided it (2026-12-21)
  - Revert "Add Shift logo assets, ox-sqlite template wiring, and sync LLVM patch"
- Changes in the translator:
  - oxlift: add Shift logo assets and theme-aware README header
  - The old plan's item codes are out of the translators' text and of what they write
  - Revert "oxlift: add Shift logo assets and theme-aware README header"

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `28cb9e08f2`, translator `db625c29c2` (the previous version: oxlift `ec70a9e156`, translator `3b2e830e67`).
- Changes in oxlift:
  - backlog: D67's state is published (ox-sqlite pull request 8, merged)
  - README: an example that is what its name says, from the present engine
  - README: its first paragraph says how the C is read now (LLVM IR; ClangIR for a library's API)
  - README: the example is a linked list's sum
  - Project management restarts: the plans are archived, the queue is the GitHub project
  - The work queue's address: the GitHub project oxlift exists (projects/1)
  - AGENTS.md: agents other than Claude find the rules and the work queue
  - The old way of working is history; docs/history says it is not in force
  - Decisions: D26 and D64 leave for the history; D29 in today's words
  - The engine's Rust is readable (C's names, one variable for a loop's value)
  - The state is `rt: &mut Runtime`; a function that uses none takes only the memory
  - `while` where clang's two tests of a loop are one; examples/; the README shows a whole program
  - bench.md: the readable engine measured against the one before, in turns
- Changes in the translator:
  - ir-rust: the Rust it writes is readable (C's names, variables, early returns)
  - ir-rust, cir-rust: the state is `rt: &mut Runtime`; a function without it takes only the memory
  - ir-rust: C's `while` where the optimizer's two tests of a loop are one

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `ec70a9e156`, translator `3b2e830e67` (the previous version: oxlift `85cf573f89`, translator `023b2cf63f`).
- Changes in oxlift:
  - platforms: record merged ox-sqlite PR #7 and 4-OS CI verification
  - D67: the old emitter is out of cir-rust (LLVM branch); the API lock
  - docs: the top level holds what is true now; the dated research is docs/history
- Changes in the translator:
  - D67: the old emitter is out of cir-rust
  - ir-rust: its report's path in oxlift (docs/history/opt-ir-2026-12.md)

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `85cf573f89`, translator `023b2cf63f` (the previous version: oxlift `55f3fcd8dc`, translator `21390e1d07`).
- Changes in oxlift:
  - opt-ir: the ox-sqlite repository holds the IR engine (pull request 5, merged)
  - platforms: Linux ARM64, macOS ARM64, Windows x86-64/ARM64 guest-ABI crt & 4-OS CI
  - platforms: run shipped-crate gates on Linux x86-64, Linux ARM64, macOS ARM64, and Windows x86-64
  - platforms: regenerate oxlift-clang.patch (Level2.rs.inc), read lock in platform_gates, update docs
  - tcl-eval: the harness builds again; SQLite's TCL suite on both engines
  - D67: deep cleaning, only the latest engine is kept
  - platforms: strip Clang-only -fgnuc-version flag for non-clang C compilers in platform_gates
- Changes in the translator:
  - cir-rust: normalize Windows paths and shared-cache keys in Level2.rs.inc
  - D67: only the latest engine (cir-rust writes a library's typed side, nothing else)

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `55f3fcd8dc`, translator `21390e1d07` (the previous version: oxlift `1bd2fea6fc`, translator `6392f0c09d`).
- Changes in oxlift:
  - Research: concepts to make the safe engine much faster
  - B-OXREPO: the ox-sqlite repository under the new name
  - D63: C only; the mentions of other languages removed
  - Research: whether the safe engine can be faster than SQLite's C
  - Backlog: P-CHECK, the fast check of the speed hypotheses, is the next step
  - Docs and plans refined: the state after phase B, S-STALE and the speed research
  - P-CHECK: the speed hypotheses measured; phase 4 planned anew
  - P-BYTES, first step: a record's view asks the block table once
  - P-APP, P-PGO: the application and PGO in ./oxlift bench
  - P-SIZE: the crates' weight measured; P-LOCAL and P-POOL's first tries
  - Report: the speed work of 2026-12-19 and 20
  - P-BYTES, second step: places in one lookup; full-size views of six records
  - P-BYTES, third step: every record but Expr and WalIndexHdr viewed whole
  - P-BORROW measured: its cheap forms give nothing after P-BYTES (decide)
  - P-SMALL, first step: memcmp by eight bytes, span functions by a table
  - P-SMALL, second step: 24-byte blocks, dead locals kept by size
  - D64: records become Rust data, the hottest first; the research in English
  - T-ORDER: SQLite's records ordered by their views at run time
  - T-MODEL measured first: typing alone gives 6%, a held reference the rest
  - T-MODEL's forms tried: none reaches a record cheaper than today's view
  - Where the rest of the gap is: without any check still 3.1x of C
  - P-LOCAL: a local's declaration keeps its block between calls
  - The approach rethought: one linear memory runs at about 2x of C
  - D65, L-MEM: the engine works in one linear memory (1.99x of C)
  - L-CHECK: the memory is a slice every function is handed (1.92x of C)
  - L-CHECK: SQLite compiled as for GCC 5.4 (1.78x of C)
  - L-CHECK: crt's scans a word at a time; the READMEs' release profile
  - bench.md: the run after crt's scans (speedtest1 1.77x, the application 1.56x)
  - L-OPT, first step: the optimized program translated (ir-rust), measured
  - L-OPT: programs and crates from the optimized program, behind OXLIFT_ENGINE=ir
  - D66: the engine is the optimized program (the IR engine is the one configuration)
- Changes in the translator:
  - oxlift: the README and comments name oxlift's present layout
  - cir-rust: --full-records, views of a record's whole size (P-BYTES)
  - cir-rust: --short-records, every other record's views of its whole size
  - cir-rust: a local in memory is made by its declaration's number
  - cir-rust: globals at addresses, handles tested live (crt's linear memory)
  - cir-rust: the memory is a slice every function is handed
  - cir-rust: a call's nocallback attribute (C's leaf) is accepted
  - ir-rust: the optimized program (LLVM IR) to safe Rust over crt
  - L-OPT: a library from both translators (ir-rust --lib, cir-rust --engine-ir)

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `1bd2fea6fc`, translator `6392f0c09d` (the previous version: oxlift).
- Changes in the translator:
  - cir-rust: Level 1 of a library without tables or an allocator; the rules in libs/
  - oxlift: the branch's files, identifiers and flags renamed from cpp2rs
  - oxlift: the branch's README names the project oxlift

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07). The first version of this repository, made with oxlift.
