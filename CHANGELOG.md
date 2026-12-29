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
- README, today's limits: with several databases open, `fork` can be
  refused, because each sets aside up to 4 GiB of address space (#41).
- Translated again: oxlift 0.2.6.
- Translated again: oxlift 0.2.7.
- Translated again: oxlift 0.2.8.
- Translated again: oxlift 0.2.9.
- Translated again: oxlift 0.2.10.
- Translated again: oxlift 0.2.11.
- Translated again: oxlift 0.2.13.
- Translated again: oxlift 0.2.14.
- Translated again: oxlift 0.2.15.
- Translated again: oxlift 0.2.16. A database file can be open in one
  connection and attached to another, in WAL mode too (#28, #31, #82). A
  file in WAL mode now has its `-shm` file, as in SQLite, so it cannot be
  read in a directory that cannot be written. While such a file is open, a
  second name of it (a hard link) is refused. README and
  `docs/ox-rusqlite.md` say how files are shared, and what deep expressions
  need in a debug build (#67).
- Translated again: oxlift 0.2.17.
- Translated again: oxlift 0.2.18.
- Translated again: oxlift 0.2.19.
- Translated again: oxlift 0.2.21.
- Translated again: oxlift 0.2.22.
- Translated again: oxlift 0.2.23.
- Translated again: oxlift 0.2.24.
- Translated again: oxlift 0.2.25.
- Translated again: oxlift 0.2.26.
- Translated again: oxlift 0.2.27.
- Translated again: oxlift 0.2.28.
- Translated again: oxlift 0.2.29.
- Translated again: oxlift 0.2.30.
- Translated again: oxlift 0.2.31.
- Translated again: oxlift 0.2.32.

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

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `fcec7b5993`, translator `d4df301efe` (the previous version: oxlift `cb6d745d3c`, translator `3302f141b5`).

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `cb6d745d3c`, translator `3302f141b5` (the previous version: oxlift `28cb9e08f2`, translator `db625c29c2`).

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `28cb9e08f2`, translator `db625c29c2` (the previous version: oxlift `ec70a9e156`, translator `3b2e830e67`).

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `ec70a9e156`, translator `3b2e830e67` (the previous version: oxlift `85cf573f89`, translator `023b2cf63f`).

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `85cf573f89`, translator `023b2cf63f` (the previous version: oxlift `55f3fcd8dc`, translator `21390e1d07`).

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `55f3fcd8dc`, translator `21390e1d07` (the previous version: oxlift `1bd2fea6fc`, translator `6392f0c09d`).

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

#### ox-sqlite

- No change to its C API (`capi`).

#### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

#### Translator

- Made with oxlift `1bd2fea6fc`, translator `6392f0c09d` (the previous version: oxlift).

### 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07). The first version of this repository, made with oxlift.
