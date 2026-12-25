<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/ox-sqlite-lockup-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/ox-sqlite-lockup-light.svg">
  <img alt="ox-sqlite" src="assets/ox-sqlite-lockup-light.svg" width="260">
</picture>

[SQLite](https://sqlite.org), translated to safe Rust. SQLite's own code,
translated to Rust by a program; not a rewrite. This repository holds two
crates made from the same C source:

| Crate | What it is |
| --- | --- |
| [ox-rusqlite](docs/ox-rusqlite.md) | the API of [rusqlite](https://crates.io/crates/rusqlite) over ox-sqlite: a program written for rusqlite switches by one line in its `Cargo.toml` |
| ox-sqlite (this page) | the whole engine in safe Rust, with SQLite's own API, function by function |

Neither has any `unsafe` code, the runtime under the engine included: each
crate's root says `#![forbid(unsafe_code)]`. The engine works in a memory
of its own, one array of bytes for each instance, and nothing it does
reaches outside it: a bug that would corrupt your program's memory in C
can spoil at most the engine's own data. A null pointer, an access outside
that memory and a handle used after its object was freed stop with a
panic.

Both are unofficial translations. They are not made, affiliated with or
endorsed by the SQLite developers, nor by rusqlite's. They are not on
crates.io yet, and their APIs may still change.

## Limits, in short

All of them, with what to do about each, are in
[docs/limitations.md](docs/limitations.md).

- **Slower than SQLite's C.** The safety costs speed
  ([numbers](reports/STATUS.md), [where it shows](docs/limitations.md#speed)).
- **One process uses a database file at a time.** Others get "database is
  locked", unless all open it with `vfs=unix`. A WAL database cannot be shared
  between processes
  ([how to share a file](docs/limitations.md#other-processes-and-other-sqlite-programs)).
- **Other SQLite programs are kept out** (the `sqlite3` tool, Python) while
  your program uses a database. On [Linux](docs/limitations.md#linux) they get
  "disk I/O error", and a folder `app.db-journal` can stay behind if your
  program is killed. On [Windows](docs/limitations.md#windows) the file cannot
  be read or copied.
- **If other SQLite programs write to the same database, or containers share
  it, turn on the feature
  [`byte_range_locks`](docs/limitations.md#the-feature-byte_range_locks).** All
  then see each other's locks. Without it a commit can be lost in rare cases,
  and a database shared between containers can be damaged. It brings in
  dependencies that have `unsafe` code.
- **Each connection has its own memory**: up to 4 GiB, set aside as address
  space, and three open files in WAL mode
  ([connections](docs/limitations.md#connections-of-one-process),
  [memory](docs/limitations.md#memory)).
- **A WAL database has one name while it is open**: no hard links, no rename
  ([files](docs/limitations.md#files)).
- **Open a database after `fork`**, not before
  ([`fork` and crashes](docs/limitations.md#fork-and-crashes)).
- **Very deep SQL can overflow the stack**, mostly in debug builds
  ([more](docs/limitations.md#deep-sql-and-the-stack)).
- **Not available:** extensions in C, encryption, memory-mapped I/O
  ([more](docs/limitations.md#what-is-not-available)).
- **64-bit little-endian targets only**: Linux, macOS and Windows
  ([platforms](docs/limitations.md#platforms-and-builds)).
- **`ox-rusqlite` differs from rusqlite in a few places**
  ([the list](docs/ox-rusqlite.md#differences-from-rusqlite)).

## SQLite is the source of truth

Everything in the crates comes from SQLite's own source code, as the
SQLite developers release it. The translation adds no features and fixes
no bugs of its own: how SQL behaves, what each function does and how it is
documented are SQLite's, and [SQLite's documentation](https://sqlite.org/docs.html)
applies as written. Where the translation behaves differently from SQLite,
other than in the [documented limits](docs/limitations.md), the translation
is wrong: please report it in this repository's issues.

## Getting started

With rusqlite's API:

```sh
cargo add ox-rusqlite --git https://github.com/timur-shaikhulin/ox-sqlite
```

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

If your project already uses rusqlite, it can try the safe translation
without changing its code:

```toml
[dependencies]
rusqlite = { package = "ox-rusqlite", git = "https://github.com/timur-shaikhulin/ox-sqlite" }
```

With SQLite's own API:

```sh
cargo add ox-sqlite --git https://github.com/timur-shaikhulin/ox-sqlite
```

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

More in [examples/](examples/README.md): the common tasks through both
APIs.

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

## How it is checked

The crates give the same results as the C build of the same sources on
SQLite's own tests: sqllogictest (millions of queries), the fuzzcheck
corpus, the shell's test scripts and speedtest1; rusqlite's own test suite
passes against ox-rusqlite; and each crate's tests cover its API,
including a virtual table, a VFS, an FTS5 tokenizer and a page cache
written in safe Rust. All of it runs on Linux x86-64; on Linux ARM64,
macOS ARM64 and Windows x86-64 the crates' own tests, rusqlite's suite and
a part of sqllogictest run. What ran on this version, with its numbers, is
in [reports/STATUS.md](reports/STATUS.md).

## How this repository is made

`crates/` and `platform/` are not written by hand: they are produced by
[oxlift](https://github.com/timur-shaikhulin/oxlift), a translator from C
to Rust, from the SQLite release that [oxlift.toml](oxlift.toml) names,
and CI fails if they differ from that translation by one byte. `reports/`
is written by the same pipeline. This page, `docs/` and `examples/` are
written by hand. A problem of the crates is fixed in oxlift and reaches
this repository with the next translation, so please report it in this
repository's issues rather than editing the code here. What changed between versions is in
[CHANGELOG.md](CHANGELOG.md).

## Attribution

The code is free for any use, commercial and closed-source included, under
the licence below. Nothing in this section is a condition; it is what we
ask:

- keep [NOTICE](NOTICE) and the first line of each generated file
  (`@generated by oxlift ...`) where you copy the code;
- say "Translated with oxlift" where you name what your work is built on;
- in a publication, cite the project by [CITATION.cff](CITATION.cff).

## Licence

The translations and the runtime are licensed under either
[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. SQLite
is in the public domain; its notice is in [NOTICE-SQLITE](NOTICE-SQLITE).
