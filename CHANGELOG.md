# Changelog

What changed in this repository. Each merged change adds a line to
"Unreleased"; a release of the crates closes that part under its version.
Merging into `main` is not a release: a release is its own pull request,
approved by the owner.

The crates' versions name the SQLite they hold: `0.1.0+sqlite.3.55.0` is
SQLite 3.55.0.

## Unreleased

## 0.2.5 (2027-01-02)

- A backup in steps no longer ends with "disk I/O error" after a rollback, or a statement
  that failed, on the source's own connection. In WAL mode one failed `INSERT` between two
  steps was enough once about 2 MB were copied (#298).
- A backup in steps inside a transaction that has read nothing goes on after its own
  connection's writes, as with SQLite in C. It began again after each (#297).
- A session whose table was dropped keeps no read lock when it is asked for its changes
  again (#296).
- Translated again: oxlift 0.2.38.

## 0.2.4 (2027-01-02)

- With an allocator that overwrites freed memory (zeroizing-alloc), opening the first
  connection took 8.2 GB of memory and several seconds, and each close some seconds more.
  It takes 135 MB and less than a tenth of a second now, and closing under 1 ms (#286).
- With an allocator that writes the zeros of new memory itself (some versions of mimalloc),
  a database in memory takes about half as much: with 600 MB in it 1.7 GB at most, 3.1 GB
  before (mimalloc 0.1.48 with its feature `v3`). `VACUUM` gives most of it back.
- Linux: a WAL database that is deleted while it is open can be written by who has it
  open, as with SQLite in C. Each write waited for the whole busy timeout before and
  failed. As in C, what is written then is lost when the last connection closes.
- `Session::changeset` and its like keep no read lock if nothing was recorded (#289).
- A backup in steps from a database in memory no longer begins again after a write that
  changed nothing (#290).
- Translated again: oxlift 0.2.37.

## 0.2.3 (2027-01-02)

- Reading values takes fewer instructions in `ox-rusqlite`: a row with a text of
  10,000 bytes 63% fewer, with a short text 19%, with four columns 18%, with one
  integer 6% (x86-64, counted with callgrind). It still takes two to three times those
  of rusqlite with SQLite in C, for the long text eight times.
- Linux, rollback journal: a read transaction takes 8% fewer instructions around a
  lookup by key. In time that is too little to measure.
- Translated again: oxlift 0.2.36.

## 0.2.2 (2027-01-01)

- Reading rows takes fewer instructions in `ox-rusqlite`: 15% fewer a row for one
  integer column, 9% for four columns, 10% for a string, 4% for a lookup by key
  (x86-64, counted with callgrind). It still takes more than twice those of rusqlite
  with SQLite in C.
- Linux: a small read or write no longer asks the system for the process's number at
  each lock. A lookup by key took longer by that since 0.1.0.
- Where a connection takes over the journal of a program that was killed, it gives its
  locks back in every case. One could stay for as long as a child process, started at
  that moment, had the file open, and others got "database is locked".
- [Known limitations](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#the-folder-can-stay-behind):
  the folder `app.db-journal` can also stay when a read or a write of a file failed,
  though the connection was closed.
- Translated again: oxlift 0.2.35.

## 0.2.1 (2027-01-01)

- **Wrong data:** a collation of the program's (`create_collation`) that panics
  fails its statement, with `Error::UnwindingPanic`, and nothing of it is written.
  It counted as "less", and the statement went on: a duplicate came into a primary
  key, an index missed rows, a `DELETE` did not find its row. rusqlite 0.44 with
  SQLite in C does that still. As when memory runs out, a transaction around the
  statement may be rolled back.
- Linux: a copy of a connection in a child made by `fork` asks whether the process
  that opened the database has ended. If the system removed that process just then,
  the copy took it to be there, and relied once more, to read, on a lock that may
  have been given back.
- The crates' descriptions and first pages say more plainly what they are for, and
  what can be checked in the package.
- Translated again: oxlift 0.2.34.

## 0.2.0 (2026-12-31)

For 0.2.0. `ox-rusqlite` has the API of **rusqlite 0.44** (0.1 has that of 0.43).
What a program must change, with each message of the compiler:
[From 0.1 to 0.2](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/ox-rusqlite.md#from-01-to-02).
Who needs rusqlite 0.43's API stays on 0.1, which gets no more versions: repairs
are made in 0.2 and later.

- **Changed, as in rusqlite 0.44:** `ToSql` and `SqlFnOutput` assign their value to
  a `types::Assign`, and `ToSqlOutput` is gone; `ffi::Error::extended_code` is a
  `NonZeroI32`; the traits of virtual tables; jiff is 1.0; `modern-full` and
  `bundled-full` no longer bring `chrono`.
- **New, as in rusqlite 0.44:** `Assign::write_text`; `?` on an error of
  `std::io` or `serde_json`; `CString` and `&'static CStr` as parameters; named
  parameters by value, `&[(":a", 1)]`.
- **Errors that were not reported:** `finish` of a transaction or a savepoint,
  `query_row`, `exists` and `execute_batch` said `Ok` when the commit at their end
  failed, for example on a deferred foreign key, and the row was not there. rusqlite
  0.44.0 does the same; repaired there after it (#2058, #2059, #2061).
- **Wrong results:** `generate_series` with a negative step, and at the largest
  numbers (rusqlite #2026); `ChangesetItem::op` and `pk` in a foreign key conflict
  (#2073); `execute_batch("PRAGMA incremental_vacuum")` freed one page (#2061).
- **An error or a value whose own code panics** (its `Display` or `Drop`, or the
  `to_sql` of a function's result) fails the statement. It stopped the engine for
  all its connections. A negative argument number for `Context::set_aux` did too.
- A crate built for a platform that is not supported says which ones are.
- Examples: full-text search and JSON.
- Documentation, after the first day on crates.io: the speed on SQLite's own
  benchmark is about 1.6 times C's time (1.56 measured; the texts of 0.1.0 say 1.5);
  macOS on Intel is not supported; how to move a file out of WAL mode; Rust 1.93
  and docs.rs are named beside the installation.
- Translated again: oxlift 0.2.33.

## 0.1.0 (2026-12-29)

The first release of the two crates.

**What they are.** SQLite 3.55.0 in safe Rust: SQLite's own code, translated to
Rust by a program ([oxlift](https://github.com/timur-shaikhulin/oxlift)); not a
rewrite. No C compiler, no `unsafe` code in the crates, nor in any crate they
depend on by default. `ox-rusqlite` has the API of rusqlite 0.43, `ox-sqlite` has
SQLite's own API. A translation of SQLite, not made or endorsed by the SQLite
developers. Rust 1.93 or newer; Linux (glibc and musl) and Windows on x86-64 and
ARM64, macOS on ARM64.

**What was checked.** The same results as SQLite in C on the 5.9 million
statements and queries of sqllogictest, each run with the optimizer on and off,
and on 46,391 cases of SQLite's fuzz corpus; the 312 of rusqlite's own tests that
apply pass. All of it ran on Linux x86-64, a part of it on Linux ARM64, macOS
ARM64 and Windows x86-64; Windows on ARM64 is allowed and was not run. The own
tests of 68 open-source projects ran on 29 December 2026: 39,405
tests, 38,798 with the same result as on C. What passed on a version is in its
[reports/STATUS.md](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/reports/STATUS.md).

**The main limits.** One process uses a database file at a time by default, and a
database in WAL mode cannot be shared between processes at all. The crates take
about 1.5 times as long as SQLite in C on its own benchmark, and about 3 to 8
times where many rows or calls cross between the engine and your code, or where
connections are opened and closed all the time. What rusqlite 0.44 changed,
extensions written in C, encryption and raw pointers are not there. All limits,
with what to do about each:
[docs/limitations.md](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md).

**What to report.** A result that differs from SQLite's, a panic, and a program
that does not work after moving from rusqlite: for the last there is
[a form](https://github.com/timur-shaikhulin/ox-sqlite/issues/new?template=moving-from-rusqlite.yml).
What to do about the usual errors of a move is in
[docs/ox-rusqlite.md](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/ox-rusqlite.md#moving-from-rusqlite-errors-and-what-to-do).

## Before the first release

What changed on `main` since the repository has its present layout, the newest
last.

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
- Translated again: oxlift 0.2.32. `Fts5ExtensionApi_xPhraseNext` and
  `Fts5ExtensionApi_xPhraseNextColumn` gave wrong positions and columns from
  the second hit on (#205). They now go on from the column and offset you pass,
  `&mut col, &mut off`, as in C: a call written for an earlier version has to
  pass them.

## Before the new layout

Entries of the time when every file here was generated and each merge was
a version; each compares a version with the one before it.
None of them was published on crates.io.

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
