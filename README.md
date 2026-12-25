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

**Today's limits** (the measured state of this version is in
[reports/STATUS.md](reports/STATUS.md): speed, size, platforms):

- The safety costs speed: the engine is slower than SQLite's C.
- One process uses a database file at a time: while it has the file in use,
  other processes get "database is locked". A file that is not in WAL mode
  can be shared with them, opened read-only or with SQLite's `unix` VFS
  ([how](docs/ox-rusqlite.md#differences-from-rusqlite)).
- On Linux, another SQLite program (the `sqlite3` tool, Python) gets "disk I/O
  error" while your program uses the database. If your program was killed, or
  ended without closing it, that goes on until the crate has used the file again
  or you removed an empty folder, `app.db-journal`
  ([why, and what to do](docs/ox-rusqlite.md#other-sqlite-programs-on-linux)).
  The feature `byte_range_locks` brings SQLite's own locks back.
- On Linux, `byte_range_locks` is the surer choice if other SQLite programs write
  to the same database. Without it a commit of such a program can still be lost
  in rare cases: beside programs of root's, on FAT, and in a file that has no
  pages yet ([more](docs/ox-rusqlite.md#other-sqlite-programs-on-linux)).
- **On Linux, do not share a database between containers**, or a container and
  its host, without that feature: the file can be damaged
  ([more](docs/ox-rusqlite.md#other-sqlite-programs-on-linux)).
- On Windows, nothing else can read or copy a database while your program uses
  it: the `sqlite3` tool says "disk I/O error", a copy fails. To copy one that
  is in use, use `Connection::backup` or `VACUUM INTO`
  ([more](docs/ox-rusqlite.md#windows)). The feature `byte_range_locks` brings
  SQLite's own locks back there too.
- Inside the process, any number of connections can use a file, or attach it,
  in WAL mode too. Each has an instance of SQLite and works beside the others,
  by SQLite's locks. Only connections that share a database in memory or a
  cache, and those of one file where memory is limited
  ([when](docs/ox-rusqlite.md#differences-from-rusqlite)), share an instance
  and take turns, one call at a time: there a callback must not use, nor wait
  for a thread that uses, another connection of the same instance.
- In WAL mode each connection has three files open, where SQLite's in one
  process share the third: allow for that in `ulimit -n`.
- `ox-rusqlite` differs from rusqlite in a few more places, for example in
  settings SQLite keeps for the whole process
  ([the list](docs/ox-rusqlite.md#differences-from-rusqlite)).
- A file in WAL mode that is open cannot be opened by a second name (a hard
  link), nor by its new name after it was renamed: "unable to open database
  file". SQLite accepts it and can damage the file, because each name has a
  log of its own. A symbolic link is the same name and works.
- In a debug build, SQL with an expression nested more than about 300 levels
  deep can overflow a thread's usual stack of 2 MB, which ends the program.
  Give the thread more stack, or build the engine with `opt-level = 1`:
  `[profile.dev.package.ox-sqlite]` in your `Cargo.toml`.
- A `LIKE` or `GLOB` pattern with many thousands of wildcards needs more stack
  than a thread's usual 2 MB (24,000 of them about 5.6 MB), which ends the
  program; SQLite's C needs more than 2 MB for it too. Where patterns come from
  outside, lower `SQLITE_LIMIT_LIKE_PATTERN_LENGTH`.
- An instance, so each connection, uses at most 4 GiB of memory, its databases
  in memory included. On Windows a connection to a file starts with 256 MiB,
  the more there are the less, down to 32 MiB, and one to a database in memory
  with 64 to 512 MiB. It grows between calls, so a single call there cannot use
  more than is left when it starts.
- Each connection sets aside up to 4 GiB of address space, and uses only what
  it needs. A limit on addresses (`ulimit -v`) or `vm.overcommit_memory=2`
  counts all of it: then the connections of a file share an instance. A global
  allocator without `alloc_zeroed`, `MALLOC_PERTURB_` and `mlockall` make all
  of it real memory, for each connection.
- Where systemd-coredump collects core dumps, a crash takes about 10 seconds
  for each open connection, because all of the addresses set aside are written
  out: some minutes for a pool of 20, and the files can stay locked meanwhile.
  `LimitCORE=0` for the service avoids it, without a dump.
- Open a database after `fork`, not before. A child that is forked while a
  connection is open shares its lock: if the parent ends without closing,
  others get "database is locked" until the child ends. Close the connection
  before the parent ends, or the inherited files in the child.
  `std::process::Command` is not affected. As SQLite says, do not use the
  parent's connection in the child: it may be refused.
- On Windows, opening a file and each write take longer the more files the
  process has open: about 1 ms more for a write beside 100, 4 ms beside 400.
- On Windows, with `ox-sqlite` used directly: after a crash while a transaction
  over attached files was being committed, open the files with this crate
  first, which rolls all of them back. Another SQLite program gets "disk I/O
  error" ([#180](https://github.com/timur-shaikhulin/ox-sqlite/issues/180)).
- In `ox-sqlite`, an FTS5 function gets a value of `xSetAuxdata` back as a
  handle only: keep Rust data in the closure. No closure can be given for
  SQLite's error log (`SQLITE_CONFIG_LOG`), a virtual table's `xFindFunction`,
  a VFS's `xSetSystemCall` and `xDlSym`, and an R-Tree query's `xDelUser`.
- Memory-mapped I/O is not used: `PRAGMA mmap_size` goes back to 0 at the
  first use of the file, as SQLite does where the system cannot map files,
  and the file is read and written as usual. Results are the same; a
  program that counts on mapping for its speed reads more slowly here. A
  larger `PRAGMA cache_size` wins part of that back for lookups, not for
  full scans.
- 64-bit little-endian targets only; the others are refused at compile
  time.

## SQLite is the source of truth

Everything in the crates comes from SQLite's own source code, as the
SQLite developers release it. The translation adds no features and fixes
no bugs of its own: how SQL behaves, what each function does and how it is
documented are SQLite's, and [SQLite's documentation](https://sqlite.org/docs.html)
applies as written. Where the translation behaves differently from SQLite,
other than in the limits above, the translation is wrong: please report it
in this repository's issues.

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
