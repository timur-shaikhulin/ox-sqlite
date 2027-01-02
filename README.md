<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://github.com/timur-shaikhulin/ox-sqlite/raw/main/assets/ox-sqlite-lockup-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="https://github.com/timur-shaikhulin/ox-sqlite/raw/main/assets/ox-sqlite-lockup-light.svg">
  <img alt="ox-sqlite" src="https://github.com/timur-shaikhulin/ox-sqlite/raw/main/assets/ox-sqlite-lockup-light.svg" width="260">
</picture>

[SQLite 3.55.0](https://sqlite.org) in safe Rust: SQLite's own code, translated
to Rust by a program; not a rewrite. No C compiler, no `unsafe` code in the
crates, nor in any crate they depend on by default. This repository holds two
crates made from the same C source:

| Crate | What it is |
| --- | --- |
| [ox-rusqlite](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/ox-rusqlite.md) | the API of [rusqlite](https://crates.io/crates/rusqlite) 0.44 |
| ox-sqlite (this page) | SQLite's own API, function by function |

A translation of SQLite, not made or endorsed by the SQLite developers, nor by
rusqlite's.

**Use it when** you want SQLite in a program that builds without a C compiler
(also for musl, as on Alpine, for static builds and when cross-compiling; the
linker Rust needs is enough), or where an error in the database engine must not
corrupt your program's memory: at worst it ends the program, with a panic as a
rule, or spoils the engine's own data, the database included.

**Do not use it when**

- other programs, processes or containers use the database file while yours
  does. One process uses a file at a time by default, and a database in WAL mode
  cannot be shared between processes at all
  ([how to share a file](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#other-processes-and-other-sqlite-programs)).
  Search your code for `journal_mode`: a program's own tests may not show this.
- you need C's speed. It takes [about 1.6 times](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/reports/STATUS.md) as long as
  SQLite in C on SQLite's own benchmark (speedtest1), and
  [about 3 to 8 times](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#speed) where many rows, or calls of
  functions written in your program, cross between the engine and your code, or
  where connections are opened and closed all the time.
- you need extensions written in C, encryption, or raw pointers.

**To check it yourself.** `#![forbid(unsafe_code)]` stands in both crates, neither
has a build script, and no C source is among the default dependencies. They do not
contain `libsqlite3-sys`, so an advisory of `cargo audit` for that crate is not
about them; a CVE of SQLite itself can be, and they hold SQLite 3.55.0. They are not
related to `oxisqlite`, a crate over another engine.

**Install.**

```sh
cargo add ox-rusqlite   # with rusqlite's API
cargo add ox-sqlite     # or with SQLite's own API
```

Rust 1.93 or newer. The documentation is on docs.rs:
[ox-rusqlite](https://docs.rs/ox-rusqlite), [ox-sqlite](https://docs.rs/ox-sqlite).

A project that uses rusqlite 0.44 itself, not through another crate such as
r2d2_sqlite, moves by one line of its `Cargo.toml`, if the three points above do
not apply to it:

```toml
rusqlite = { package = "ox-rusqlite", version = "0.2" }
```

A project on rusqlite 0.43 takes `version = "0.1"`, or changes its code to 0.44's
API: [From 0.1 to 0.2](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/ox-rusqlite.md#from-01-to-02).

A debug build of the engine is about ten times slower. These lines in your
`Cargo.toml` keep `cargo test` and `cargo run` fast:

```toml
[profile.dev.package.ox-sqlite]
opt-level = 3
```

The first build takes longer with them (115 s where it was 32 s, measured once), the
next ones do not: Cargo keeps the engine built.

The APIs may still change. What to do about an error after the move is in
[Moving from rusqlite](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/ox-rusqlite.md#moving-from-rusqlite-errors-and-what-to-do).
If that does not help, please report it with
[this form](https://github.com/timur-shaikhulin/ox-sqlite/issues/new?template=moving-from-rusqlite.yml);
an AI agent may do so too.

**What proves it.** It gives the same results as SQLite in C on the 5.9 million
statements and queries of sqllogictest, each run with the optimizer on and off,
and on 46,391 cases of SQLite's fuzz corpus, and passes the 304 of rusqlite's own
tests that can be run against it ([how this is counted](#how-it-is-checked);
[what passed on this version](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/reports/STATUS.md)). The own tests of 68
open-source projects ran on 31 December 2026 (a 69th does not compile with
`ox-rusqlite`): 39,408 tests, 38,800 with the same result as on C; most of the
others open one file from two processes or read the files beside an open database
([the report](https://github.com/timur-shaikhulin/ox-sqlite-qa/blob/main/checks/8-real-projects/README.md)).
AI agents write the translator; a change is accepted only when the tests against C
pass.

**All limits**, and what to do about each: [docs/limitations.md](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md).

## Getting started

With rusqlite's API:

```rust
use ox_rusqlite::{params, Connection, Result};

fn main() -> Result<()> {
    let db = Connection::open_in_memory()?;
    db.execute_batch("CREATE TABLE fruit(name TEXT, n INTEGER)")?;
    db.execute("INSERT INTO fruit VALUES (?1, ?2)", params!["apple", 3])?;
    db.execute("INSERT INTO fruit VALUES (?1, ?2)", params!["pear", 4])?;
    let total: i64 = db.query_row("SELECT sum(n) FROM fruit", [], |row| row.get(0))?;
    assert_eq!(total, 7);
    Ok(())
}
```

With SQLite's own API (the crate `ox-sqlite`, added the same way):

```rust
use ox_sqlite::*;

fn main() -> Result<()> {
    let mut lib = Library::new();
    let db = lib.sqlite3_open(":memory:")?;
    let (stmt, _rest) = lib.sqlite3_prepare_v2(db, Some(b"SELECT 6 * 7"))?;
    let stmt = stmt.expect("a statement");
    assert_eq!(lib.sqlite3_step(stmt)?, Step::Row);
    assert_eq!(lib.sqlite3_column_int(stmt, 0), 42);
    lib.sqlite3_finalize(stmt)?;
    lib.sqlite3_close(db)?;
    Ok(())
}
```

More in [examples/](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/examples/README.md): the common tasks through both
APIs.

## More limits, in short

Beside the three above. All of them, with what to do about each, are in
[docs/limitations.md](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md).

- **Other SQLite programs are kept out** (the `sqlite3` tool, Python) while
  your program uses a database. On [Linux](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#linux) they get
  "disk I/O error": a folder `app.db-journal` stands beside the database as long
  as it is open. It stays if your program is killed or ends with a connection
  open, until one of these crates opens and closes the file again. On
  [Windows](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#windows) the file cannot be read or copied.
- **If other SQLite programs write to the same database, or containers share
  it, turn on the feature
  [`byte_range_locks`](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#the-feature-byte_range_locks).** All
  then see each other's locks. Without it a commit can be lost in rare cases,
  and a database shared between containers can be damaged. It does not let two
  use the file at the same time: that needs `file:app.db?vfs=unix` too, and is
  not possible in WAL mode. It brings in dependencies that have `unsafe` code.
- **Each connection has its own memory**: up to 4 GiB, set aside as address
  space (with an old version of the allocator mimalloc, and with some others,
  128 MiB of real memory to start with), and three open files in WAL mode, four
  on Linux
  ([connections](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#connections-of-one-process),
  [memory](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#memory)).
- **A WAL database has one name while it is open**: no hard links, no rename
  ([files](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#files)).
- **Open a database after `fork`**, not before
  ([`fork` and crashes](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#fork-and-crashes)).
- **Very deep SQL can overflow the stack**, mostly in debug builds
  ([more](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#deep-sql-and-the-stack)).
- **64-bit little-endian targets only**: Linux and Windows on x86-64 and ARM64,
  macOS on ARM64, not on Intel
  ([platforms](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#platforms-and-builds)).
- **`ox-rusqlite` differs from rusqlite in a few places**
  ([the list](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/ox-rusqlite.md#differences-from-rusqlite)).

## SQLite is the source of truth

Everything in the crates comes from SQLite's own source code, as the
SQLite developers release it. The translation adds no features and fixes
no bugs of its own: how SQL behaves, what each function does and how it is
documented are SQLite's, and [SQLite's documentation](https://sqlite.org/docs.html)
applies as written. Where the translation behaves differently from SQLite,
other than in the [documented limits](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md), the translation
is wrong: please report it in this repository's issues.

## ox-sqlite: SQLite's own API

The crate's root is SQLite's C API, function by function, with the same
names and arguments but safe types: handles instead of pointers, slices
instead of buffers, closures instead of function pointers. A `Library` is
one instance of SQLite, with its own memory; its functions are its
methods. It covers every function of `sqlite3.h` that this configuration
builds, and each one is called by a test. Use it when you are porting C
code, or need what rusqlite's API does not offer.

SQLite is translated once with a fixed set of options: rusqlite's bundled
options plus FTS5, R-Tree, sessions, the pre-update hook, snapshots,
`carray`, normalized SQL and the math functions. Cargo features cannot
change them, because they would need a new translation.

## What "safe" means here

Each crate's root says `#![forbid(unsafe_code)]`, the runtime under the engine
included. The engine works in a memory of its own, one array of bytes for each
instance, and nothing it does reaches outside it. A null pointer, an access
outside that memory and a handle used after its object was freed stop with a
panic. An error that stays inside that memory is not noticed: there it does what
it does in C, so the engine's own data can be wrong, and with them the database
file. A full stack or refused memory ends the program.

## How it is checked

- **sqllogictest**: 622 files, 5,939,879 statements and queries, each run twice
  ([counted here](https://github.com/timur-shaikhulin/ox-sqlite-qa/blob/main/reports/upstream-tests.md)),
  through ox-sqlite and again through ox-rusqlite;
- **SQLite's fuzz corpus**: 46,391 cases, the same output and exit code as the C
  build of the same sources. They are what `fuzzdata1.db` to `fuzzdata8.db` of
  SQLite's release hold: 35,930 SQL scripts, and 10,461 databases, on each
  of which one script runs;
- **the shell's test scripts and speedtest1**: the same output as the C build;
- **rusqlite 0.44's own test suite**, built against ox-rusqlite;
- **each crate's own tests**, which cover its API, including a virtual table, a
  VFS, an FTS5 tokenizer and a page cache written in safe Rust.

All of it runs on Linux x86-64; on Linux ARM64, macOS ARM64 and Windows x86-64
the crates' own tests, rusqlite's suite and a part of sqllogictest run. Which of
these checks passed on this version is in
[reports/STATUS.md](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/reports/STATUS.md);
the numbers of statements and cases above are counted in the test files, not
there.
[ox-sqlite-qa](https://github.com/timur-shaikhulin/ox-sqlite-qa) compares the
crates with SQLite's C every night, by checks of its own.

## How this repository is made

`crates/` and `platform/` are not written by hand: they are produced by
[oxlift](https://github.com/timur-shaikhulin/oxlift), a translator from C
to Rust, from the SQLite release that [oxlift.toml](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/oxlift.toml) names,
and CI fails if they differ from that translation by one byte. `reports/`
is written by the same pipeline. This page, `docs/` and `examples/` are
written by hand. A problem of the crates is fixed in oxlift and reaches
this repository with the next translation, so please report it in this
repository's issues rather than editing the code here. What changed between
versions is in [CHANGELOG.md](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/CHANGELOG.md).

## Attribution

The code is free for any use, commercial and closed-source included, under
the licence below. Nothing in this section is a condition; it is what we
ask:

- keep [NOTICE](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/NOTICE) and the first line of each generated file
  (`@generated by oxlift ...`) where you copy the code;
- say "Translated with oxlift" where you name what your work is built on;
- in a publication, cite the project by [CITATION.cff](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/CITATION.cff).

## Licence

The translations and the runtime are licensed under either
[MIT](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/LICENSE-MIT) or [Apache-2.0](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/LICENSE-APACHE), at your option. SQLite
is in the public domain; its notice is in [NOTICE-SQLITE](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/NOTICE-SQLITE).
