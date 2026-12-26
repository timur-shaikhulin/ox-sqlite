# ox-rusqlite

rusqlite's API over SQLite translated to safe Rust. The crate's root says
`#![forbid(unsafe_code)]`, and so does the engine's, ox-sqlite: no
`unsafe` in either, and no C compiler.

```sh
cargo add ox-rusqlite --git https://github.com/timur-shaikhulin/ox-sqlite
```

An unofficial translation of [SQLite](https://sqlite.org): not affiliated
with or endorsed by the SQLite developers, nor with rusqlite. It is not on
crates.io yet.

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

If you know rusqlite, you know this API. Moving an existing project is
usually a matter of renaming the dependency:

```toml
[dependencies]
rusqlite = { package = "ox-rusqlite", git = "https://github.com/timur-shaikhulin/ox-sqlite" }
```

## What it is

The crate follows rusqlite: `Connection`, `Statement`, `Row`, `params!`,
transactions and savepoints, user functions and aggregates, collations,
hooks, incremental blobs, backup, serialization, sessions and virtual
tables. rusqlite's own test suite, compiled against this crate, passes
every test that safe Rust can express. Two cannot: SQLite writing through a raw
pointer, and reading a changeset through `& &mut dyn Read`.

It is generated, as the engine is: the translator writes it from one
pattern bound to SQLite's own API, ox-sqlite's. A `Connection` gives
access to that API through `Connection::capi()`.

The price of the safe engine is speed. If you need C's speed and can
accept the engine's sharing your program's memory, use rusqlite itself
with its bundled C build.

## Differences from rusqlite

**The engine's limits come first**, and they are in
[limitations.md](limitations.md): sharing a file with other processes and
other SQLite programs, connections and their memory, files, `fork`, platforms.
Read that page before you move a program that shares its database.

What differs in rusqlite's API itself:

- **No raw pointers.** Whatever needs one is not available:
  `Connection::handle()`, `ToSqlOutput::Pointer`, `Row::get_pointer`. Use
  SQLite's own API instead (`Connection::capi()`). A virtual table's
  `Inserts::on_conflict` and `Updates::on_conflict` take no handle, and
  `auto_extension::register_auto_extension` takes a Rust function
  (rusqlite's takes a C one and is `unsafe`). The
  `pointer` feature and loading C extensions are not available.
- **SQLite's error log is not available** (`trace::config_log` and
  `trace::log`), and `PRAGMA temp_store_directory` holds for one connection
  only ([more](limitations.md#connections-of-one-process)).
- **`ChangesetIter::start_strm` always fails** with `SQLITE_MISUSE`. Give the
  stream to `Changegroup::add_stream`, then go through `output()?.iter()`
  ([#192](https://github.com/timur-shaikhulin/ox-sqlite/issues/192)).
- **Connections are `Send`**, so values held by a virtual table must be
  `Send` too. The `array` module's `Rc` stays with the statement; SQLite gets a
  copy of its values.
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
  ([more](limitations.md#connections-of-one-process)). A function in the name
  of an `ATTACH` is called twice. If the shared database is opened with
  `vfs=memdb`, a file attached to it needs a VFS in its name
  (`file:app.db?vfs=unix-excl` on Linux): else what is attached is a database
  in memory by that name, not the file, as in SQLite.
- **A query is run again by itself after "out of memory"**, where memory starts
  small ([when](limitations.md#memory)): before its first row only, and not if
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
  between the calls for two rows.
- **`ffi`.** `code_to_str` gives SQLite's own text for a code, which is
  worded otherwise than rusqlite's. The constants `SQLITE_TRACE_*`,
  `SQLITE_PREPARE_*`, `SQLITE_DESERIALIZE_*` and `SQLITE_SERIALIZE_NOCOPY`
  are `i32`, not `u32`; their values are the same.

### Other SQLite programs on Linux

Moved to [limitations.md](limitations.md#linux).

### Windows

Moved to [limitations.md](limitations.md#windows).

Cargo features with rusqlite's names turn on the same optional
conversions (`chrono`, `time`, `jiff`, `uuid`, `url`, `serde_json`,
`i128_blob`, the `csvtab`, `array` and `series` virtual tables,
`unlock_notify`); rusqlite's other features are accepted and change
nothing, because the engine always has what they turn on. Cargo refuses the
ones for what is not available: `load_extension`, `loadable_extension`,
`pointer`, and SQLCipher's, because the engine has no encryption.

## More

The repository's [README](../README.md) says how the crates are made and
checked; [examples/](../examples/README.md) has the common tasks as
rusqlite's code; the measured state of this version is in
[reports/STATUS.md](../reports/STATUS.md).
