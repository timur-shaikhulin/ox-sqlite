# ox-rusqlite

The API of [rusqlite](https://crates.io/crates/rusqlite) 0.44 over
[SQLite 3.55.0](https://sqlite.org) in safe Rust: SQLite's own code, translated to
Rust by a program; not a rewrite. No C compiler, no `unsafe` code in the crate,
nor in any crate it depends on by default. The engine is a crate of its own,
[ox-sqlite](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/README.md), which has SQLite's own API. A translation of SQLite,
not made or endorsed by the SQLite developers, nor by rusqlite's.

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
cargo add ox-rusqlite
```

Rust 1.93 or newer. The documentation is on [docs.rs](https://docs.rs/ox-rusqlite).
The API may still change before 1.0.

A project that uses rusqlite 0.44 itself, not through another crate such as
r2d2_sqlite or rusqlite_migration
([what to do then](#a-crate-between-your-program-and-rusqlite)), moves by one line
of its `Cargo.toml`, if the three points above do not apply to it:

```toml
rusqlite = { package = "ox-rusqlite", version = "0.2" }
```

A project on rusqlite 0.43 takes `version = "0.1"`, which has that API, or changes
its code to 0.44's: [From 0.1 to 0.2](#from-01-to-02).

A debug build of the engine is about ten times slower. These lines in your
`Cargo.toml` keep `cargo test` and `cargo run` fast:

```toml
[profile.dev.package.ox-sqlite]
opt-level = 3
```

The first build takes longer with them (115 s where it was 32 s, measured once), the
next ones do not: Cargo keeps the engine built.

Keep the features the line has: [most names](#cargo-features) are the same. What
to do about an error is in
[Moving from rusqlite](#moving-from-rusqlite-errors-and-what-to-do). If that does
not help, please report it with
[this form](https://github.com/timur-shaikhulin/ox-sqlite/issues/new?template=moving-from-rusqlite.yml);
an AI agent may do so too.

**What proves it.** It gives the same results as SQLite in C on the 5.9 million
statements and queries of sqllogictest, each run with the optimizer on and off,
and passes the 304 of rusqlite's own tests that can be run against it; the engine also does on
46,391 cases of SQLite's fuzz corpus
([how this is counted](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/README.md#how-it-is-checked);
[what passed on this version](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/reports/STATUS.md)). The own tests of 68 open-source projects ran on 31
December 2026 (a 69th does not compile with this crate): 39,408 tests, 38,800
with the same result as on C;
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

The API is that of **rusqlite 0.44** (0.44.0, 10 December 2026), with the repairs of
wrong results and hidden errors that rusqlite made after it
([below](#repaired-since-rusqlite-0440)). What differs:

- **No raw pointers.** Whatever needs one is not available:
  `Connection::handle()`, `Row::get_pointer`, the six `unsafe` methods of
  `types::Assign` (`assign_text`, `assign_blob`, `assign_ptr` and the others; use
  `assign_transient_text` and `assign_transient_blob`), and the C
  functions in `ffi` (`ffi::sqlite3_changes` and the others). Use
  SQLite's own API instead (`Connection::capi()`). A virtual table's
  `Inserts::on_conflict` and `Updates::on_conflict` take no handle, and
  `auto_extension::register_auto_extension` takes a Rust function
  (rusqlite's takes a C one and is `unsafe`). The
  `pointer` feature and loading C extensions are not available.
- **`prepare_and_bind!` and `prepare_cached_and_bind!` are not available**, nor is
  the feature `rusqlite-macros` that turns them on. Bind each parameter by its
  name ([how](#a-program-written-for-rusqlite-044)).
- **SQLite's error log is not available** (`trace::config_log` and
  `trace::log`), and `PRAGMA temp_store_directory` holds for one connection
  only ([more](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#connections-of-one-process)).
- **`ChangesetIter::start_strm` always fails** with `SQLITE_MISUSE`. Give the
  stream to `Changegroup::add_stream`, then go through `output()?.iter()`
  ([#192](https://github.com/timur-shaikhulin/ox-sqlite/issues/192)).
- **Virtual tables are safe traits.** `VTab` and `VTabCursor` are implemented
  without `unsafe`, and without the fields of type `ffi::sqlite3_vtab`. A cursor
  is `Send` and borrows nothing from its table: it has a copy of what it reads, or
  shares it in an `Arc`.
- **A list for `rarray` can be given by reference** (`params![list]`), where
  rusqlite 0.44 compiles and then fails with `PointerMustBePassedByValue`.
- **A `Session` ends the preupdate hook** of its connection, and the hook is not
  called again when the session is dropped: set it again. rusqlite 0.44.0 can
  crash here.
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

### Repaired since rusqlite 0.44.0

rusqlite's own repairs, made after 0.44.0 and not in one of its releases yet. A
program sees them as an error it was not told of before, or as other rows:

- `Transaction::finish`, `Savepoint::finish`, `query_row`, `exists` and
  `execute_batch` return the error of a commit that fails at the end, for example
  on a deferred foreign key. 0.44.0 says `Ok`, and the row is not there
  (rusqlite #2058, #2059, #2061);
- `execute_batch("PRAGMA incremental_vacuum")` frees every page it is asked for,
  not one (#2061);
- `generate_series` goes the way its step's sign says: `(10, 1, -3)` gives 10, 7,
  4, 1, and `(1, 10, -3)` nothing; 0.44.0 has it the other way round. It stops at
  the largest number. The column `step` has the step as it was given (#2026);
- `ChangesetItem::op` and `pk` are an error in a `SQLITE_CHANGESET_FOREIGN_KEY`
  conflict, which is of no single change (#2073);
- a `CString` or a `&'static CStr` as a parameter is stored as its text (#2067).

One gap of 0.44.0 stays, as closing it changes the API: an authorizer sees
`ATTACH ?1`, or any file name that is not a literal, as `AuthAction::Unknown` with
the code 24, and `DETACH` as 25. To forbid both, deny those too:

```rust
use ox_rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use ox_rusqlite::{Connection, Result};

fn main() -> Result<()> {
    let mut db = Connection::open_in_memory()?;
    db.authorizer(Some(|c: AuthContext<'_>| match c.action {
        AuthAction::Attach { .. } | AuthAction::Detach { .. } => Authorization::Deny,
        AuthAction::Unknown { code: 24 | 25, .. } => Authorization::Deny,
        _ => Authorization::Allow,
    }))?;
    assert!(db.execute("ATTACH ?1 AS other", ["other.db"]).is_err());
    Ok(())
}
```

### Cargo features

rusqlite's names are accepted, so a line of `Cargo.toml` can keep them. These turn
on what they do in rusqlite: `chrono`, `time`, `jiff`, `uuid`, `url`, `serde_json`
and `i128_blob` (conversions; `jiff` is jiff 1.0), `csvtab`, `array`, `series`, `unlock_notify` and
`extra_check`. The others (`bundled`, `buildtime_bindgen`, `bundled-windows`,
`functions`, `hooks`, `fallible_uint`, `wasm-bindgen` and so on) change nothing, because there is no C library to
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
error: failed to select a version for the requirement `ox-rusqlite = "^0.44"`
candidate versions found which didn't match: 0.2.0+sqlite.3.55.0, 0.1.0+sqlite.3.55.0
```

The version in the line is ox-rusqlite's own, `0.2`, not rusqlite's.

```text
package `app` depends on `ox-rusqlite` with feature `sqlcipher` but `ox-rusqlite` does not have that feature.
package `app` depends on `ox-rusqlite` with feature `rusqlite-macros` but `ox-rusqlite` does not have that feature.
```

Take the feature out if the program does not need what it stands for; the refused
names are [above](#cargo-features). For `rusqlite-macros` see
`prepare_and_bind` [below](#a-program-written-for-rusqlite-044). A database
encrypted with SQLCipher cannot be read with this crate: stay with rusqlite.

```text
error: rustc 1.88.0 is not supported by the following packages:
  ox-rusqlite@0.2.0+sqlite.3.55.0 requires rustc 1.93.0
```

`rustup update`: rusqlite 0.44 needs Rust 1.89, this crate 1.93.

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

```toml
[package]
name = "rusqlite"
version = "0.44.0"
edition = "2024"

[features]
# every name of a feature that your crates ask rusqlite for (Cargo names one that is missing)
bundled = []

[dependencies]
ox-rusqlite = "0.2"
```

Its `rusqlite/src/lib.rs`:

```rust,ignore
pub use ox_rusqlite::*;
```

And your own `Cargo.toml`:

```toml
[dependencies]
rusqlite = "0.44"

[patch.crates-io]
rusqlite = { path = "rusqlite" }
```

The other crates must be of versions that ask for rusqlite 0.44. This was run with
`r2d2_sqlite` 0.39 and `tokio-rusqlite` 0.11. `rusqlite_migration` 2.9,
`deadpool-sqlite` 0.15, `async-sqlite` 0.8, `refinery` 0.10 and `reedline` 0.54 still
asked for 0.43 on 31 December 2026: with one of them, stay on ox-rusqlite 0.1
and put `0.43.0`, `0.1` and `0.43` in the three places above.

When it is right, `cargo tree -i libsqlite3-sys` ends with "did not match any
packages". Cargo reads `[patch.crates-io]` only in the project it builds: if
yours is a library, each program that uses it needs the same patch.

### A program written for rusqlite 0.44

| Message | What to do |
| --- | --- |
| E0425: cannot find function `sqlite3_total_changes` in module `ffi`<br>E0599: no method named `handle` found for struct `Connection` | Use SQLite's functions through `capi()`, as below. For `sqlite3_libversion` there is `rusqlite::version()`. |
| cannot find macro `prepare_and_bind` in this scope<br>E0432: unresolved import `rusqlite::prepare_and_bind`<br>E0433: cannot find `prepare_and_bind` in `rusqlite`<br>(or `prepare_cached_and_bind`) | Bind each parameter by its name: `let mut stmt = db.prepare("SELECT $name")?;` and `stmt.raw_bind_parameter("$name", name)?;`, then `raw_query()` as before. With `prepare_cached` the same. Or `stmt.query(named_params! {"$name": name})?`. |
| E0599: no associated function or constant named `from_handle_owned` found for struct `Connection` | A connection that C code opened cannot be used. Open the file with `Connection::open`. |
| E0599: no method named `get_pointer` found for reference `&ox_rusqlite::Row<'_>`<br>E0277: the trait bound `(Rc<T>, &CStr): ToSql` is not satisfied | A Rust value reaches SQL in the closure of a function, in the `Aux` of a virtual table, or, if it is a list, by `rarray`. |
| E0199: implementing the trait `VTab` is not unsafe (or `VTabCursor`)<br>E0425: cannot find type `sqlite3_vtab` in this scope (or `sqlite3_vtab_cursor`; E0432 where it is imported) | Virtual tables: write `impl VTab for Table` and `impl VTabCursor for Cursor` without `unsafe`. Take the field `base`, `#[repr(C)]` and `unsafe impl Send` out. |
| E0477: the type `Cursor<'a>` does not fulfill the required lifetime<br>E0478: lifetime bound not satisfied | A virtual table's cursor borrows its table. Give it a copy of the rows, or share them in an `Arc`: `type Cursor<'a> = Cursor;`. |
| E0599: no method named `assign_text` found for struct `Assign<'v>` (or `assign_blob`)<br>E0425: cannot find function, tuple struct or tuple variant `SQLITE_TRANSIENT` in module `ffi` | `a.assign_transient_text(text)` and `a.assign_transient_blob(bytes)`, without `unsafe` and the destructor. |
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

### From 0.1 to 0.2

Version 0.1 has the API of rusqlite 0.43, version 0.2 that of 0.44. A database file
is the same for both. The same steps move a program written for rusqlite 0.43
itself.

**Stay on 0.1** if another crate of your program needs rusqlite 0.43
([which](#a-crate-between-your-program-and-rusqlite)), and move when it has a
release for 0.44: 0.1 gets no more versions, and repairs are made in 0.2 and later.
What 0.2.0 repaired is still wrong in 0.1. Most of all, `finish` of a transaction,
`query_row`, `exists` and `execute_batch` can return `Ok` when the commit at their
end failed, for example on a deferred foreign key
([the list](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/CHANGELOG.md#020-2026-12-31)).

**Most programs** change the version in `Cargo.toml` and nothing else. What
changed is in the traits a program implements itself (`ToSql`, `SqlFnOutput`,
virtual tables), in the type of an error's code, and in jiff. A type of your own
as a parameter now assigns its value where it returned it:

```rust
use ox_rusqlite::types::{Assign, ToSql};
use ox_rusqlite::{Connection, Result};

struct Id(i64);

impl ToSql for Id {
    // 0.1: fn to_sql(&self) -> Result<ToSqlOutput<'_>> { Ok(self.0.into()) }
    fn to_sql(&self, a: Assign<'_>) -> Result<()> {
        a.assign_int(self.0)
    }
}

fn main() -> Result<()> {
    let db = Connection::open_in_memory()?;
    let id: i64 = db.query_row("SELECT ?1", [Id(7)], |row| row.get(0))?;
    assert_eq!(id, 7);
    Ok(())
}
```

| Message | What to do |
| --- | --- |
| E0432: unresolved import `rusqlite::types::ToSqlOutput` (or E0425)<br>E0050: method `to_sql` has 1 parameter but the declaration in trait `ox_rusqlite::ToSql::to_sql` has 2 | As above: `assign_int`, `assign_real`, `assign_transient_text`, `assign_transient_blob`, `assign_null`; `write_text` for text made piece by piece. |
| E0061: this method takes 1 argument but 0 arguments were supplied | `self.0.to_sql()` in a `to_sql` of your own: `self.0.to_sql(a)`. |
| E0050: method `to_sql` has 1 parameter but the declaration in trait `ox_rusqlite::functions::SqlFnOutput::to_sql` has 2 | `fn to_sql(&self, a: Assign<'_>) -> Result<SubType>`: assign the value, then return the subtype. |
| a function that returned `ToSqlOutput` | Return a `Value`, or another type that is `ToSql`. |
| E0308: mismatched types: expected `NonZero<i32>`, found `i32` (or found integer) | `e.extended_code.get()` to read an error's code. To make an error: `ffi::Error::new(code)`, which panics for 0. |
| E0277: the trait bound `jiff::civil::Date: ToSql` is not satisfied | The feature `jiff` is for jiff 1.0: raise jiff in your `Cargo.toml`. |
| E0277: the trait bound `NaiveDate: ToSql` is not satisfied | `modern-full` and `bundled-full` no longer bring `chrono`: name the feature `chrono` too. |
| E0195: lifetime parameters or bounds on associated type `Cursor` do not match the trait declaration | A virtual table: `type Cursor<'a> = Cursor;` and `fn open(&self)`. |
| E0053: method `connect` has an incompatible type for trait: expected `str`, found `[u8]` | `connect` and `create` get their names as `&str` and the arguments as `&[&str]`; `vtab::parameter` takes a `&str`. |
| E0053: method `filter` has an incompatible type for trait: expected `CStr`, found `str` | `idx_str: Option<&CStr>`. `set_idx_str` returns a `Result`: add `?`. |
| E0277: the type ... may contain interior mutability and a reference may not be safely transferable across a catch_unwind boundary | The `Aux` of a virtual table must be `RefUnwindSafe`: wrap it in `std::panic::AssertUnwindSafe`. |
| E0599: no variant, associated function, or constant named `SQLITE_DBCONFIG_FP_DIGITS` found for enum `ox_rusqlite::config::DbConfig` | Take it out: rusqlite 0.44 has it no longer. |

Without a message of the compiler:

- errors that 0.1 did not report, and other rows of `generate_series`: see
  [Repaired since rusqlite 0.44.0](#repaired-since-rusqlite-0440);
- an empty text given to `IndexInfo::set_idx_str` reaches `filter` as `None`,
  not as `Some("")`, and one with a NUL is an error;
- the error of a virtual table whose text is empty or has a NUL shows SQLite's own
  message;
- the texts of a few errors, such as that of `pragma_update` for a value it does
  not take.

### When the program runs

| What you see | Why, and what to do |
| --- | --- |
| "database is locked" from a second process, after 5 seconds or the busy timeout | The file belongs to the process that has it open, as long as a connection is open, idle or not, and for reads too. Programs that open it, do their work and close it wait for each other and need nothing. To use it at the same time, open it as `file:app.db?vfs=unix` in every process; not possible in WAL mode ([more](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#other-processes-and-other-sqlite-programs)). |
| "disk I/O error" in the `sqlite3` tool, Python or another SQLite program, on Linux | Your program has the database open, or ended without closing it: a folder `app.db-journal` keeps others out. Close the connections; what to do about [a folder that stayed](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#the-folder-can-stay-behind). |
| "the source path is neither a regular file nor a symlink to a regular file", or another error in code that copies, lists or deletes the files beside an open database, on Linux | The same folder. Copy with `Connection::backup` or `VACUUM INTO`, or skip folders; with the feature `byte_range_locks` there is none. |
| tests, or a debug build, several times slower than with rusqlite | The engine is compiled without optimization: `opt-level = 3` for it, as under "Install" above. In a release build see [Speed](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#speed). |
| the first connection takes some 0.1 s and 100 to 300 MB of memory | The program's allocator is an old mimalloc, maybe by another crate: `cargo update -p mimalloc`; or one that overwrites freed memory, such as zeroizing-alloc ([memory](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#memory)). |
| "out of memory" where there is enough | Memory starts small on Windows, on small machines and with some allocators, such as an old mimalloc: make the statement again, or split it ([memory](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/docs/limitations.md#memory)). |

## More

The repository's [README](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/README.md) says how the crates are made and
checked; the measured state of this version is in
[reports/STATUS.md](https://github.com/timur-shaikhulin/ox-sqlite/blob/main/reports/STATUS.md).
