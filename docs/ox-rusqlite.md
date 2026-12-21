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
every test that safe Rust can express.

It is generated, as the engine is: the translator writes it from one
pattern bound to SQLite's own API, ox-sqlite's. A `Connection` gives
access to that API through `Connection::capi()`.

The price of the safe engine is speed. If you need C's speed and can
accept the engine's sharing your program's memory, use rusqlite itself
with its bundled C build.

## Differences from rusqlite

- **One process per database file.** While a connection has a file open,
  another process (the `sqlite3` tool included) is refused it. WAL works
  inside the process.
- **Connections take turns.** The connections of one database file share
  one instance of SQLite, and each call holds it for the call: a pool and
  threads work, one at a time. Other files and in-memory databases have
  instances of their own.
- **No raw pointers.** Whatever needs one is not available:
  `Connection::handle()`, `ToSqlOutput::Pointer`, `Row::get_pointer`. Use
  SQLite's own API instead (`Connection::capi()`). A virtual table's
  `Inserts::on_conflict` and `Updates::on_conflict` take no handle, and
  `auto_extension::register_auto_extension` takes a Rust function. The
  `pointer` feature and loading C extensions are not available.
- **Connections are `Send`**, so values held by a virtual table must be
  `Send` too.

Cargo features with rusqlite's names turn on the same optional
conversions (`chrono`, `time`, `jiff`, `uuid`, `url`, `serde_json`,
`i128_blob`, the `csvtab`, `array` and `series` virtual tables,
`unlock_notify`); rusqlite's other features are accepted and change
nothing, because the engine always has what they turn on.

## More

The repository's [README](../README.md) says how the crates are made and
checked; [examples/](../examples/README.md) has the common tasks as
rusqlite's code; the measured state of this version is in
[reports/STATUS.md](../reports/STATUS.md).
