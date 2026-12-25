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

- **One process per database file.** While a connection has a file in use,
  another process (the `sqlite3` tool included) is refused it: "database is
  locked". A file that is not in WAL mode can be shared with other
  processes, by SQLite's own locks: open it read-only, or with the `unix`
  VFS (`Connection::open("file:app.db?vfs=unix")`), and have no other
  connection of your process use it in the default way at the same time.
- **On Linux other SQLite programs are kept out by a folder**
  ([below](#other-sqlite-programs-on-linux)), unless the feature
  `byte_range_locks` is on.
- **WAL works inside the process.** As in SQLite, a file in WAL mode has a
  `-shm` file beside it. Where that file cannot be made, in a directory that
  cannot be written, even a read fails (`SQLITE_READONLY`, or
  `SQLITE_CANTOPEN` if a log was left there).
- **One name per open WAL file.** Unlike in SQLite, a file in WAL mode that
  is open is refused by another name (a hard link), and by its new name
  after it was renamed: "unable to open database file"
  (`SQLITE_CANTOPEN`). With two names it would have two logs, which can
  damage it. A symbolic link is the same name. If a `-wal` file is left when
  the last connection closes, open the file by its first name once, which
  copies the log into it, before you use the other name. After a rename,
  give the file its first name back to do that: as in SQLite, the log keeps
  the old name, and until then the new name does not show what is in it.
- **A WAL file that was deleted and made anew.** If your program deletes the
  file of a database in WAL mode while a connection to it is open, and makes the
  database again under the same name, it gets "disk I/O error"
  (`SQLITE_IOERR_LOCK`) until the old connection is closed; SQLite goes on.
  Close the connections first, or delete `app.db-wal` and `app.db-shm` together
  with the file
  ([#216](https://github.com/timur-shaikhulin/ox-sqlite/issues/216)).
- **Each connection has an instance of SQLite.** Threads with a connection each
  work at the same time, and wait for each other's locks as in rusqlite. Only
  connections that share a database in memory, by its name, or the cache of a
  file (`cache=shared`) share an instance and take turns, one call at a time;
  and all connections to one file where the process may not have much memory
  set aside (`ulimit -v`, `vm.overcommit_memory` 2; Windows, beyond 32
  connections). A function, hook or other callback of yours runs in the middle
  of such a call, so there it must not use, nor wait for a thread that uses,
  another connection that shares it.
- **A shared in-memory database cannot be attached beside another main
  database.** `file:m?mode=memory&cache=shared`, `file:/m?vfs=memdb` and
  `file::memory:?cache=shared` live in one instance, that of the connection
  which uses the name first. A connection with another main database, also one
  to the same file, that attaches or opens it gets an error ("the shared
  in-memory database "m" is in use ...", `SQLITE_CANTOPEN`), until the first
  has detached or closed it. To share one beside a file, open it by its name in
  each connection, and attach the file to that:
  `Connection::open("file:m?mode=memory&cache=shared")?.execute("ATTACH
  'app.db' AS app", [])`. (An `ATTACH` made through
  `capi()` is not seen: it gets an empty database of its own, as a second
  `Library` does.) A function in the name of an `ATTACH` is called twice. If the
  shared database is opened with `vfs=memdb`, a file attached to it needs a VFS in
  its name (`file:app.db?vfs=unix-excl` on Linux): else what is attached is a
  database in memory by that name, not the file, as in SQLite.
- **A connection's memory grows between its calls, not in one.** Each connection
  has room for 4 GiB from the start, as address space, not as memory in use; less
  on a machine with less than 8 GB, under a limit (`ulimit -v`), and on Windows,
  where it counts as used: a connection to a file starts with 256 MiB there, the
  more there are the less, down to 32 MiB. A statement that needs more at once
  fails with "out of memory". As where SQLite has no memory, that can end the open
  transaction, undone, also if the statement only reads: ask `is_autocommit()`
  after it, or what you write next is on its own. Tried again it has more. A query
  is run again by itself, before its first row only, and not if a transaction has
  ended by it, if it has called a function of yours, or if it is traced.
- **In WAL mode each connection has three files open**, where SQLite's in one
  process have two and share the third: allow for that in `ulimit -n`.
- **A writer that does not wait is refused more often** than by SQLite in C, in
  WAL mode beside threads that read without a pause (some percent of its writes,
  where C had half a percent). Keep a busy timeout (5 seconds, if you set none).
- **The default VFS on Linux is `unix-excl`**, not `unix`. It matters for a
  shared in-memory database whose name gives a VFS:
  `file:q?vfs=unix&mode=memory&cache=shared` is another database than the same
  name without `vfs=unix`. Write the name the same way everywhere
  ([#257](https://github.com/timur-shaikhulin/ox-sqlite/issues/257)).
- **No raw pointers.** Whatever needs one is not available:
  `Connection::handle()`, `ToSqlOutput::Pointer`, `Row::get_pointer`. Use
  SQLite's own API instead (`Connection::capi()`). A virtual table's
  `Inserts::on_conflict` and `Updates::on_conflict` take no handle, and
  `auto_extension::register_auto_extension` takes a Rust function. The
  `pointer` feature and loading C extensions are not available.
- **`ChangesetIter::start_strm` always fails** with `SQLITE_MISUSE`. Give the
  stream to `Changegroup::add_stream`, then go through `output()?.iter()`
  ([#192](https://github.com/timur-shaikhulin/ox-sqlite/issues/192)).
- **Connections are `Send`**, so values held by a virtual table must be
  `Send` too.
- **What SQLite keeps for the whole process belongs to one instance.**
  `PRAGMA temp_store_directory` holds for that connection only. To set the directory of temporary files for all, set the
  environment variable `SQLITE_TMPDIR` (on Windows `TMP`) before the first
  connection is opened. SQLite's error log (`trace::config_log` and
  `trace::log`) is not available.
- **A changed `TZ` is seen.** The date functions' `localtime` and `utc` use
  the environment variable `TZ` as it is at the call. With SQLite's C on
  Linux, a change while the program runs has no effect.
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

The crate locks files with what Rust's standard library has. On Linux SQLite in
C does not see those locks, so other programs are kept out in another way: while
a connection uses a database, the name of its journal (`app.db-journal`) is a
folder. They take it for a journal they cannot read, and give up with "disk I/O
error" ("unable to open database file" where they write to a file that has no
pages yet). The crate's own journal is a file in that folder. A file that another
program has locked, also only to read, when a connection asks for it is refused:
"database is locked".

- **Do not share a database between containers**, or between a container and its
  host, without `byte_range_locks`. Neither side is told that the other uses the
  file, and it can be damaged. Do not mount a database file alone into a
  container (`-v app.db:/app.db`), with or without the feature: what SQLite keeps
  beside the file is not shared then. Mount its folder. A container that keeps a
  database to itself is fine.
- **What is left without `byte_range_locks`.** When another program was killed in a
  transaction, this crate takes its journal over. A program of root's that comes
  in just then can lose a commit, and so can any program where the file system
  has no permissions (FAT) or the journal is another user's. So can one that
  writes to a file without pages while this crate does
  ([#227](https://github.com/timur-shaikhulin/ox-sqlite/issues/227)). Versions up
  to oxlift 0.2.27 had more such cases
  ([#253](https://github.com/timur-shaikhulin/ox-sqlite/issues/253),
  [#261](https://github.com/timur-shaikhulin/ox-sqlite/issues/261)).
- If your program is killed, or ends with a connection open (one in a `static`,
  or by `std::process::exit`), the folder stays until this crate opens the file
  and closes it again. To use the file with another program first, when no
  program has it open, in its folder:

  ```sh
  rmdir app.db-journal
  mv app.db-journal/* app.db-hot && rm -d app.db-journal && mv app.db-hot app.db-journal
  rmdir "$(readlink app.db-journal)" && rm app.db-journal
  ```

  Each of the three does nothing where it does not fit. The first is for an empty
  folder. The second gives a journal in it the name that SQLite looks for: it is
  needed to repair the database, so do not delete it. The third is for a link to
  an empty folder, `app.db-ox-jrn0`, which a kill can leave. If there is a folder
  after that, open the database with this crate. ("Permission denied": `chmod u+x
  app.db-journal` first. "Unable to open database file", from this crate too:
  `chmod u+rw app.db-journal`, if that is a file, as the user who owns it.)
- After a crash, copy, rename or restore a database together with its
  `app.db-journal`, as SQLite asks for (`cp -r`: it may be a folder). If this
  crate says "disk I/O error" and the folder has several files, crashed states of
  the database were mixed by copying: move the database and its folder away
  together, then put the copy you want in their place, with its own folder.
- To put a backup that has no journal in the place of a database, delete the
  database and its `app.db-journal` first, with `rm -r` (`remove_dir_all`):
  `rm -f` and `remove_file` do not delete a folder. As with SQLite, a journal
  that is left there after a crash can be written into the backup.
- A program that copies the files beside a database in use one by one, or asks
  that they be regular files, meets the folder. Do not remove the folder while the
  database is open: this crate makes it again before it writes, but another
  program may come in between.
- It does not work in a folder your program may not write to: there another
  program is only refused if it has the file locked first. Nor against a program
  that opens a file without pages with `journal_mode=MEMORY` or `OFF`.
- A connection opened read-only, or with `vfs=unix`, has the folder only while it
  reads or writes. Others can use the file in between. That costs time: a read of
  its own, without `BEGIN`, takes some 0.1 ms. Read several in one transaction, or
  use `byte_range_locks`
  ([#223](https://github.com/timur-shaikhulin/ox-sqlite/issues/223)).
- Processes with this crate read a file at the same time only if they opened it
  read-only. A writer gets "database is locked" as long as the reads of other
  processes overlap; SQLite lets it go first. Try again, or use
  `byte_range_locks`
  ([#234](https://github.com/timur-shaikhulin/ox-sqlite/issues/234)).
- With `journal_mode=TRUNCATE` or `PERSIST` no journal is left beside the
  database after the last connection is closed
  ([#251](https://github.com/timur-shaikhulin/ox-sqlite/issues/251)). With
  `vfs=unix` none is kept between transactions either. In a folder where your
  program may not make files, a kept journal is what lets it write: do not open
  such a database with this crate as another user, or use `byte_range_locks`.

Versions 0.2.23 to 0.2.26 of oxlift kept others out by a link in the same place,
which could damage or lose data after a kill and beside other programs. Files
they left are understood. Do not use one of them and a newer version on the same
file at the same time.

To share files with other programs by SQLite's own locks, turn on
`byte_range_locks`:

```toml
ox-rusqlite = { git = "https://github.com/timur-shaikhulin/ox-sqlite", features = ["byte_range_locks"] }
```

It brings in the crate `nix`, which has `unsafe` code. macOS does not need it;
Windows: below.

### Windows

- **The whole file is locked** while a connection uses it, with what Rust's
  standard library has, and Windows then lets no other program read a byte of
  it: other SQLite programs say "disk I/O error", and a copy fails. A connection
  opened read-only locks it only while it reads.
- A connection that can write takes the file for itself, also to read. Processes
  with this crate read a file at the same time only if they opened it read-only.
- Within your program, a connection that can write gets "database is locked"
  while a read-only one that was opened before it is in the middle of reading.
  Not in WAL mode.
- The feature `byte_range_locks` turns SQLite's own locks on: other SQLite
  programs are told "database is locked" while they have to wait, and the file
  can be copied. It brings in the crates `file-guard` and `winapi`, which have
  `unsafe` code.
- **The time zone is the one at the first use.** The crate asks for it once, by
  starting Windows' own program `tzutil`. Where that is missing, local time is an
  error ("local time unavailable"); set `TZ` then, to a name such as
  `Europe/Berlin`.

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
