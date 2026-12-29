# ox-rusqlite

The API of [rusqlite](https://crates.io/crates/rusqlite) 0.43 over
[SQLite 3.55.0](https://sqlite.org) in safe Rust: SQLite's own code, translated to
Rust by a program; not a rewrite. No C compiler, no `unsafe` code in the crate,
nor in any crate it depends on by default. The engine is a crate of its own,
[ox-sqlite](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/README.md), which has SQLite's own API. A translation of SQLite,
not made or endorsed by the SQLite developers, nor by rusqlite's.

**Use it when** you want SQLite in a program that builds without a C compiler
(also for Alpine/musl and when cross-compiling; the linker Rust needs is
enough), or where an error in the database engine must not corrupt your
program's memory: at worst it ends the program, with a panic as a rule, or
spoils the engine's own data, the database included.

**Do not use it when**

- other programs, processes or containers use the database file while yours
  does. One process uses a file at a time by default, and a database in WAL mode
  cannot be shared between processes at all
  ([how to share a file](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#other-processes-and-other-sqlite-programs)).
- you need C's speed. It takes [about 1.5 times](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/reports/STATUS.md) as long as
  SQLite in C on SQLite's own benchmark (speedtest1), and
  [about 3 to 8 times](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#speed) where many rows, or calls of
  functions written in your program, cross between the engine and your code, or
  where connections are opened and closed all the time.
- you need what rusqlite 0.44 changed, extensions written in C, encryption, or
  raw pointers.

**Install.**

<!-- until the release -->
The crate is not on crates.io yet. This takes it from its repository:

```sh
cargo add ox-rusqlite --git https://github.com/timur-shaikhulin/ox-sqlite
```

A project that uses rusqlite 0.43 itself, not through another crate such as
r2d2_sqlite, moves by one line of its `Cargo.toml`, if the three points above do
not apply to it:

```toml
rusqlite = { package = "ox-rusqlite", git = "https://github.com/timur-shaikhulin/ox-sqlite" }
```
<!-- at the release
```sh
cargo add ox-rusqlite
```

A project that uses rusqlite 0.43 itself, not through another crate such as
r2d2_sqlite, moves by one line of its `Cargo.toml`, if the three points above do
not apply to it:

```toml
rusqlite = { package = "ox-rusqlite", version = "0.1" }
```
-->

A debug build of the engine is about ten times slower. These lines in your
`Cargo.toml` keep `cargo test` and `cargo run` fast:

```toml
[profile.dev.package.ox-sqlite]
opt-level = 3
```

Keep the features the line has: [most names](#cargo-features) are the same. What
to do about an error is in
[Moving from rusqlite](#moving-from-rusqlite-errors-and-what-to-do). If that does
not help, please report it with
[this form](https://github.com/timur-shaikhulin/ox-sqlite/issues/new?template=moving-from-rusqlite.yml);
an AI agent may do so too.

**What proves it.** It gives the same results as SQLite in C on the 5.9 million
statements and queries of sqllogictest, each run with the optimizer on and off,
and passes the 312 of rusqlite's own tests that apply; the engine also does on
46,391 cases of SQLite's fuzz corpus
([how this is counted](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/README.md#how-it-is-checked);
[what passed on this version](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/reports/STATUS.md)). The own tests of 68 open-source projects ran on 29
December 2026: 39,405 tests, 38,798 with the same result as on C;
most of the others open one file from two processes or read the files beside an
open database
([the report](https://github.com/timur-shaikhulin/ox-sqlite-qa/blob/main/checks/8-real-projects/README.md)).
AI agents write the translator; a change is accepted only when the tests against C
pass.

**All limits**, and what to do about each: [limitations.md](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md), and
for rusqlite's API [below](#differences-from-rusqlite).

## Getting started

```rust
use ox_rusqlite::{params, Connection, Result};

fn main() -> Result<()> {
    let db = Connection::open_in_memory()?;
    db.execute_batch("CREATE TABLE fruit(name TEXT, n INTEGER)")?;
    db.execute("INSERT INTO fruit VALUES (?1, ?2)", params!["apple", 3])?;
    db.execute("INSERT INTO fruit VALUES (?1, ?2)", params!["pear", 4])?;

    let mut stmt = db.prepare("SELECT name FROM fruit WHERE n > ?1")?;
    let names: Vec<String> = stmt.query_map([3], |row| row.get(0))?.collect::<Result<_>>()?;
    assert_eq!(names, ["pear"]);
    Ok(())
}
```

## What it has

`Connection`, `Statement`, `Row`, `params!`, transactions and savepoints, user
functions and aggregates, collations, hooks, incremental blobs, backup,
serialization, sessions and virtual tables, as rusqlite has them. FTS5, R-Tree
and SQLite's math functions are always there. More of it as
short programs is in [examples/](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/examples/README.md). `Connection::capi()`
gives access to SQLite's own API, ox-sqlite's.

The crate is generated, as the engine is: the translator writes it from one
pattern bound to ox-sqlite's API.

## Differences from rusqlite

**The engine's limits come first**, and they are in
[limitations.md](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md): sharing a file with other processes and
other SQLite programs, connections and their memory, files, `fork`, platforms.
Read that page before you move a program that shares its database.

The API is that of **rusqlite 0.43** (0.43.0). rusqlite's newest version is 0.44
(10 December 2026); what it changed is not here, and is listed
[below](#a-program-written-for-rusqlite-044).

What differs from 0.43 itself:

- **No raw pointers.** Whatever needs one is not available:
  `Connection::handle()`, `ToSqlOutput::Pointer`, `Row::get_pointer`, and the C
  functions in `ffi` (`ffi::sqlite3_changes` and the others). Use
  SQLite's own API instead (`Connection::capi()`). A virtual table's
  `Inserts::on_conflict` and `Updates::on_conflict` take no handle, and
  `auto_extension::register_auto_extension` takes a Rust function
  (rusqlite's takes a C one and is `unsafe`). The
  `pointer` feature and loading C extensions are not available.
- **`prepare_and_bind!` and `prepare_cached_and_bind!` are not available**, nor is
  the feature `rusqlite-macros` that turns them on. Bind each parameter by its
  name ([how](#a-program-written-for-rusqlite-043)).
- **SQLite's error log is not available** (`trace::config_log` and
  `trace::log`), and `PRAGMA temp_store_directory` holds for one connection
  only ([more](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#connections-of-one-process)).
- **`ChangesetIter::start_strm` always fails** with `SQLITE_MISUSE`. Give the
  stream to `Changegroup::add_stream`, then go through `output()?.iter()`
  ([#192](https://github.com/timur-shaikhulin/ox-sqlite/issues/192)).
- **Virtual tables are safe traits.** `VTab` and `VTabCursor` are implemented
  without `unsafe` and without a lifetime, and without the fields of type
  `ffi::sqlite3_vtab`. A table and its cursors are `Send`, and a cursor borrows
  nothing from its table. A plan's text that is not UTF-8 (`set_idx_cstr`)
  reaches `filter` with U+FFFD for each invalid byte
  ([#204](https://github.com/timur-shaikhulin/ox-sqlite/issues/204)).
- **Values that are read are copied**: an argument that a function of yours asks
  for, and the list given to `rarray`. What that costs is in
  [Speed](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#speed).
- **Stricter or milder in a few places.** A NUL byte in the SQL of
  `execute_batch`, or in the name of a savepoint, a schema or a parameter, is
  `Error::NulError`: SQLite would ignore the text after it. A transaction or
  savepoint with `DropBehavior::Panic` panics when it is dropped open, but not
  when its `commit` fails (that is the error, and it is rolled back), and not
  during another panic, where rusqlite ends the process. `restore` from a file
  that does not exist is an error, where rusqlite makes the file and empties
  the destination.
- **A shared in-memory database cannot be attached beside another main
  database**: the second connection gets an error, not an empty database
  ([more](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#connections-of-one-process)). A function in the name
  of an `ATTACH` is called twice. If the shared database is opened with
  `vfs=memdb`, a file attached to it needs a VFS in its name
  (`file:app.db?vfs=unix-excl` on Linux): else what is attached is a database
  in memory by that name, not the file, as in SQLite.
- **A query is run again by itself after "out of memory"**, where memory starts
  small ([when](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#memory)): before its first row only, and not if
  a transaction has ended by it, if it has called a function of yours, or if it
  is traced.
- **A statement that waits for a lock of a connection it shares an instance
  with** is tried again after each wait, and a progress handler is called for
  the steps of each try. One that has given a row or called a function of yours
  is not started again: it fails with "database is locked" at once, without
  waiting for the busy timeout.
- **Callbacks that can run again.** While a call waits for a lock, the progress
  handler can be called for each try, the authorizer too for `VACUUM`, a pragma
  that needs a lock (`journal_mode`, `wal_checkpoint`, `user_version`) and a
  changeset's `apply`, and a trace for the statements of an `apply`. Functions,
  collations, the update and commit hooks and a virtual table's `sync` are not
  called again.
- **An aggregate's state is `'static`.** `Aggregate<A, T>` needs an `A`
  that borrows nothing (rusqlite's may), as safe Rust cannot keep another
  between the calls for two rows
  ([#209](https://github.com/timur-shaikhulin/ox-sqlite/issues/209)).
- **`Name::as_cstr` gives a `Cow<CStr>`**, where rusqlite gives a type of its
  own ([#215](https://github.com/timur-shaikhulin/ox-sqlite/issues/215)).
- **`serialize::Data` and `vtab::IndexConstraintOp` are `#[non_exhaustive]`**: a
  `match` on them needs a last arm `_`.
- **`ffi`.** `code_to_str` gives SQLite's own text for a code, which is
  worded otherwise than rusqlite's. The constants `SQLITE_TRACE_*`,
  `SQLITE_PREPARE_*`, `SQLITE_DESERIALIZE_*` and `SQLITE_SERIALIZE_NOCOPY`
  are `i32`, not `u32`; their values are the same.

### Cargo features

rusqlite's names are accepted, so a line of `Cargo.toml` can keep them. These turn
on what they do in rusqlite: `chrono`, `time`, `jiff`, `uuid`, `url`, `serde_json`
and `i128_blob` (conversions), `csvtab`, `array`, `series`, `unlock_notify` and
`extra_check`. The others (`bundled`, `buildtime_bindgen`, `bundled-windows`,
`functions`, `hooks`, `fallible_uint` and so on) change nothing, because there is no C library to
build and the engine always has what they turn on.

Cargo refuses the names of what is not available
([#199](https://github.com/timur-shaikhulin/ox-sqlite/issues/199)):

- `load_extension`, `loadable_extension` and `pointer`: they need C pointers;
- `sqlcipher`, `bundled-sqlcipher`, `bundled-sqlcipher-vendored-openssl` and
  `codec`: the engine has no encryption;
- `rusqlite-macros`: its macros, `prepare_and_bind!` and
  `prepare_cached_and_bind!`, are not available;
- `default`, if a line names it among its features: this crate has no default
  features. `default-features = false` can stay.

[`byte_range_locks`](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#the-feature-byte_range_locks) is this crate's
own: SQLite's own locks on Linux and Windows, for a database that other SQLite
programs or containers use. It brings in dependencies that have `unsafe` code.

## Moving from rusqlite: errors and what to do

Each entry is a message, cut to the part to search for, and what to do about it:
of [Cargo](#messages-of-cargo), of the compiler, and
[when the program runs](#when-the-program-runs). Those of the compiler come from small programs that compile with
rusqlite, built against this crate with Rust 1.100, and each change of code was
built too. The compiler says `ox_rusqlite` where your code says `rusqlite`: that is
the name of the package.

### Messages of Cargo

```text
error: failed to select a version for the requirement `ox-rusqlite = "^0.43"`
candidate versions found which didn't match: 0.1.0+sqlite.3.55.0
```

The version in the line is ox-rusqlite's own, `0.1`, not rusqlite's.

```text
package `app` depends on `ox-rusqlite` with feature `sqlcipher` but `ox-rusqlite` does not have that feature.
package `app` depends on `ox-rusqlite` with feature `rusqlite-macros` but `ox-rusqlite` does not have that feature.
```

Take the feature out if the program does not need what it stands for; the refused
names are [above](#cargo-features). For `rusqlite-macros` see
`prepare_and_bind` [below](#a-program-written-for-rusqlite-043). A database
encrypted with SQLCipher cannot be read with this crate: stay with rusqlite.

```text
error: rustc 1.88.0 is not supported by the following packages:
  ox-rusqlite@0.1.0+sqlite.3.55.0 requires rustc 1.93.0
```

`rustup update`: rusqlite 0.43 needs Rust 1.89, this crate 1.93.

### A crate between your program and rusqlite

```text
error[E0308]: mismatched types
expected `&Connection`, found `&PooledConnection<_>`
expected `&mut Connection`, found `&mut MutexGuard<'_, RawMutex, _>`
```

A crate such as `r2d2_sqlite`, `rusqlite_migration` or `tokio-rusqlite` depends on
rusqlite itself, so its `Connection` is another type, and
`cargo tree -i libsqlite3-sys` shows that the C library is still built. The line in
your `Cargo.toml` does not reach such a crate. A small crate of your own that is
named `rusqlite` and stands in its place does. Its `rusqlite/Cargo.toml`, beside
your `src`:

<!-- until the release -->
```toml
[package]
name = "rusqlite"
version = "0.43.0"
edition = "2024"

[features]
# every name of a feature that your crates ask rusqlite for (Cargo names one that is missing)
bundled = []

[dependencies]
ox-rusqlite = { git = "https://github.com/timur-shaikhulin/ox-sqlite" }
```
<!-- at the release
```toml
[package]
name = "rusqlite"
version = "0.43.0"
edition = "2024"

[features]
# every name of a feature that your crates ask rusqlite for (Cargo names one that is missing)
bundled = []

[dependencies]
ox-rusqlite = "0.1"
```
-->

Its `rusqlite/src/lib.rs`:

```rust,ignore
pub use ox_rusqlite::*;
```

And your own `Cargo.toml`:

```toml
[dependencies]
rusqlite = "0.43"

[patch.crates-io]
rusqlite = { path = "rusqlite" }
```

The other crates must be of versions that ask for rusqlite 0.43. This was run with
`r2d2_sqlite` 0.38, `rusqlite_migration` 2.9 and `tokio-rusqlite` 0.10;
`tokio-rusqlite` 0.11 asks for 0.44, and brings the C library back.

When it is right, `cargo tree -i libsqlite3-sys` ends with "did not match any
packages". Cargo reads `[patch.crates-io]` only in the project it builds: if
yours is a library, each program that uses it needs the same patch.

### A program written for rusqlite 0.43

| Message | What to do |
| --- | --- |
| E0425: cannot find function `sqlite3_total_changes` in module `ffi`<br>E0599: no method named `handle` found for struct `Connection` | Use SQLite's functions through `capi()`, as below. For `sqlite3_libversion` there is `rusqlite::version()`. |
| cannot find macro `prepare_and_bind` in this scope<br>E0432: unresolved import `rusqlite::prepare_and_bind`<br>E0433: cannot find `prepare_and_bind` in `rusqlite`<br>(or `prepare_cached_and_bind`) | Bind each parameter by its name: `let mut stmt = db.prepare("SELECT $name")?;` and `stmt.raw_bind_parameter("$name", name)?;`, then `raw_query()` as before. With `prepare_cached` the same. Or `stmt.query(named_params! {"$name": name})?`. |
| E0599: no associated function or constant named `from_handle_owned` found for struct `Connection` | A connection that C code opened cannot be used. Open the file with `Connection::open`. |
| E0599: no method named `get_pointer` found for reference `&ox_rusqlite::Row<'_>`<br>E0599: no variant, associated function, or constant named `from_rc` found for enum `ToSqlOutput<'a>` | A Rust value reaches SQL in the closure of a function, in the `Aux` of a virtual table, or, if it is a list, by `rarray`. |
| E0107: trait takes 0 lifetime arguments but 1 lifetime argument was supplied<br>E0199: implementing the trait `VTabCursor` is not unsafe<br>E0599: no associated function or constant named `default` found for struct `sqlite3_vtab` | Virtual tables: write `impl VTab for Table` and `impl VTabCursor for Cursor`, without `unsafe` and `'vtab`, and `fn open(&mut self)`. Take the field `base` and `#[repr(C)]` out. |
| lifetime may not live long enough: returning this value requires that `'1` must outlive `'static` | In a virtual table's `open`: the cursor borrows the table. Give it a copy of the rows, or share them in an `Arc`. |
| E0061: this method takes 0 arguments but 1 argument was supplied | `args.on_conflict()`, without the handle and without `unsafe`. |
| E0310: the parameter type `A` may not live long enough | In a function that is generic over an aggregate's state: add `+ 'static` to the bounds of `A`. |
| E0308: mismatched types: expected `CString`, found `Cow<'_, CStr>`<br>E0310: the parameter type `impl Name` may not live long enough<br>E0597: `vfs` does not live long enough<br>E0658: use of unstable library feature `str_as_str` | A name that is kept: `name.as_cstr()?.into_owned()` instead of `.to_owned()`. `(*name.as_cstr()?).to_owned()` compiles with both crates. |
| E0004: non-exhaustive patterns: `_` not covered | A `match` on `serialize::Data` or `vtab::IndexConstraintOp`: add `_ => unreachable!()`. |
| E0308: mismatched types: expected `u32`, found `i32` | A constant of `ffi`, such as `SQLITE_TRACE_STMT`: add `as u32`. |
| E0425: cannot find function `config_log` in module `trace` | Take the call out: SQLite's error log is not available. |
| E0432: unresolved import `rusqlite::auto_extension::RawAutoExtension` | Give `register_auto_extension` a Rust function, `fn(Connection) -> Result<()>`, without `unsafe`. |
| E0432: unresolved import `rusqlite::LoadExtensionGuard`<br>E0599: no method named `load_extension` found for struct `Connection` | Extensions in C cannot be loaded. Write the function in Rust (`create_scalar_function`), or stay with rusqlite. |

`capi()` gives the library and the connection's handle in it. The library is held
as long as the first of the two lives, so let it go before the next call of the
connection:

```rust
use ox_rusqlite::{Connection, Result};

fn main() -> Result<()> {
    let db = Connection::open_in_memory()?;
    db.execute_batch("CREATE TABLE t(a); INSERT INTO t VALUES (1)")?;
    let changes = {
        let (mut lib, handle) = db.capi();
        lib.sqlite3_total_changes(handle)
    };
    assert_eq!(changes, 1);
    Ok(())
}
```

### A program written for rusqlite 0.44

A program for 0.44 that uses nothing of what follows moves by the same line, as
rustyline does. rusqlite 0.44 changed traits that programs implement. The repair
is to write the program as for 0.43 ([#195](https://github.com/timur-shaikhulin/ox-sqlite/issues/195)):

| Message | What to do |
| --- | --- |
| E0432: unresolved import `rusqlite::types::Assign`<br>E0050: method `to_sql` has 2 parameters but the declaration in trait `ox_rusqlite::ToSql::to_sql` has 1 | `fn to_sql(&self) -> Result<ToSqlOutput<'_>>`, which returns the value: `Ok(self.0.into())` instead of `a.assign_int(self.0)`. |
| E0277: `?` couldn't convert the error to `ox_rusqlite::Error`<br>the trait `From<std::io::Error>` is not implemented (or `From<serde_json::Error>`) | `.map_err(\|e\| Error::ToSqlConversionFailure(Box::new(e)))?`, or an error type of your own. |
| E0277: the trait bound `&[(&str, {integer}); 2]: Params` is not satisfied | Give the values as references, `&[(":a", &1), (":b", &2)]`, or use `named_params!`. |
| E0277: the trait bound `CString: ToSql` is not satisfied | Bind a `&str`: `name.to_str()?`. |
| E0277: the trait bound `jiff::civil::Date: ToSql` is not satisfied | The feature `jiff` is for jiff 0.2, as in rusqlite 0.43. |
| E0599: no method named `get` found for type `i32` | `extended_code` is the number itself: take `.get()` out. |
| E0432: unresolved imports `rusqlite::vtab::sqlite3_vtab`, `rusqlite::vtab::sqlite3_vtab_cursor`<br>E0199: implementing the trait `VTab` is not unsafe | Virtual tables: as in the table above, and `type Cursor` without a lifetime, `connect` with its names as `&[u8]`, `open(&mut self)`, and `filter` with `Option<&str>`. |
| E0599: no variant, associated function, or constant named `SQLITE_LIMIT_CTES` found for enum `ox_rusqlite::limits::Limit` | `lib.sqlite3_limit(handle, ffi::Limit::SQLITE_LIMIT_CTES, 1)` with `capi()`. |
| E0599: no variant, associated function, or constant named `SQLITE_DBCONFIG_VDBE_TRACE` found for enum `ox_rusqlite::config::DbConfig` | Take it out: with rusqlite 0.44 and its own SQLite the call only fails. |

Without a message of the compiler, these behave as in 0.43 and not as in 0.44:

- the error of a virtual table with an empty text stays empty, and a NUL in it
  becomes `␀`; 0.44 gives SQLite's own message for both
  ([#197](https://github.com/timur-shaikhulin/ox-sqlite/issues/197));
- a plan's text (`IndexInfo::set_idx_str`) that is empty reaches `filter` as
  `Some("")`, and a NUL in it becomes `␀`; 0.44 gives `None` for both;
- the texts of a few errors, such as that of `pragma_update` for a value it does
  not take, and of a time that is not UTF-8.

### When the program runs

| What you see | Why, and what to do |
| --- | --- |
| "database is locked" from a second process, after 5 seconds or the busy timeout | The file belongs to the process that has it open, as long as a connection is open, idle or not, and for reads too. Programs that open it, do their work and close it wait for each other and need nothing. To use it at the same time, open it as `file:app.db?vfs=unix` in every process; not possible in WAL mode ([more](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#other-processes-and-other-sqlite-programs)). |
| "disk I/O error" in the `sqlite3` tool, Python or another SQLite program, on Linux | Your program has the database open, or ended without closing it: a folder `app.db-journal` keeps others out. Close the connections; what to do about [a folder that stayed](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#the-folder-can-stay-behind). |
| "the source path is neither a regular file nor a symlink to a regular file", or another error in code that copies, lists or deletes the files beside an open database, on Linux | The same folder. Copy with `Connection::backup` or `VACUUM INTO`, or skip folders; with the feature `byte_range_locks` there is none. |
| tests, or a debug build, several times slower than with rusqlite | The engine is compiled without optimization: `opt-level = 3` for it, as under "Install" above. In a release build see [Speed](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#speed). |
| the first connection takes some 0.1 s and 100 to 300 MB of memory | The program's allocator is an old mimalloc, maybe by another crate: `cargo update -p mimalloc` ([memory](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#memory)). |
| "out of memory" where there is enough | Memory starts small on Windows, on small machines and with an old mimalloc: make the statement again, or split it ([memory](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#memory)). |

## More

The repository's [README](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/README.md) says how the crates are made and
checked; the measured state of this version is in
[reports/STATUS.md](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/reports/STATUS.md).
