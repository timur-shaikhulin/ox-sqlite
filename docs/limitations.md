# Limits

Where the crates do less than SQLite's C or behave differently, and what to do
about it. They hold for both crates, since ox-rusqlite runs on ox-sqlite; what
differs only in rusqlite's API is in
[ox-rusqlite.md](ox-rusqlite.md#differences-from-rusqlite). Anything else that
differs from SQLite is a bug: please report it in this repository's issues.

- [Speed](#speed)
- [Other processes and other SQLite programs](#other-processes-and-other-sqlite-programs)
  - [Linux](#linux): [the folder can stay behind](#the-folder-can-stay-behind),
    [copies and backups](#copies-backups-and-restores),
    [other differences](#other-differences-on-linux)
  - [Windows](#windows)
  - [The feature `byte_range_locks`](#the-feature-byte_range_locks)
- [Connections of one process](#connections-of-one-process)
- [Memory](#memory)
- [Files](#files)
- [`fork` and crashes](#fork-and-crashes)
- [Deep SQL and the stack](#deep-sql-and-the-stack)
- [Platforms and builds](#platforms-and-builds)
- [What is not available](#what-is-not-available)

## Speed

The safety costs speed: the engine is slower than SQLite's C. The measured
numbers of this version are in [reports/STATUS.md](../reports/STATUS.md): about
1.6 times C's time on SQLite's own benchmark. Where it shows most, as times of
what rusqlite with SQLite's C takes for the same:

| What | Times | What to do |
| --- | --- | --- |
| a query that gives many rows to the program ([#219](https://github.com/timur-shaikhulin/ox-sqlite/issues/219)) | 2.9 to 3.5 | let SQL sum, filter and group, and give out fewer rows |
| a function of yours, called for many rows ([#260](https://github.com/timur-shaikhulin/ox-sqlite/issues/260), [#193](https://github.com/timur-shaikhulin/ox-sqlite/issues/193)) | 3.4 to 4.6 | use SQLite's own functions where they do |
| reads and writes of 8 bytes in an open blob, and its `reopen` ([#239](https://github.com/timur-shaikhulin/ox-sqlite/issues/239)) | 2.9 to 3.6 | read and write larger pieces |
| the rows of a virtual table: your own, `csv` ([#242](https://github.com/timur-shaikhulin/ox-sqlite/issues/242)) | 3.0 to 5.0 | copy a table that is read often into an ordinary one |
| the rows of `rarray` and `generate_series` ([#242](https://github.com/timur-shaikhulin/ox-sqlite/issues/242)) | 5.8 to 9.2 | the same |
| opening, using and closing a file ([#37](https://github.com/timur-shaikhulin/ox-sqlite/issues/37)) | 5.7 to 7.0 | keep connections open, or use a pool |
| the same with a database in memory ([#37](https://github.com/timur-shaikhulin/ox-sqlite/issues/37)) | 3.5 to 4.3 | the same |

(oxlift 0.2.31, Linux x86-64, 26 to 28 December 2026, four runs of
[ox-sqlite-qa](https://github.com/timur-shaikhulin/ox-sqlite-qa).) Opening a file
takes some 0.2 to 0.4 ms longer.

- **A debug build is about ten times slower**, since Cargo compiles the engine
  without optimization then. The tests of one project took 30 s with rusqlite,
  271 s after the move, and 19 s with these lines in its `Cargo.toml`:

  ```toml
  [profile.dev.package.ox-sqlite]
  opt-level = 3
  ```

- **Your release profile applies to the engine**, which is Rust, not a C library
  compiled apart. With `opt-level = "z"` for your program, give the engine
  `[profile.release.package.ox-sqlite]` with `opt-level = 3`. `lto = "thin"` and
  `codegen-units = 1` can make it faster: one query took 0.15 s instead of 0.29.
- **Values that cross to your code are copied.** An argument that your function
  reads is copied first, also if it looks at one byte: some tens of µs for each MB.
  One that it does not read is not
  ([#193](https://github.com/timur-shaikhulin/ox-sqlite/issues/193)). The list given to `rarray` is
  copied when it is first bound to a statement: some 25 ms for a million numbers.
  Keep the statement and bind the same `Rc` again, and it is not copied again
  ([#202](https://github.com/timur-shaikhulin/ox-sqlite/issues/202)).
- Memory-mapped I/O is not used: `PRAGMA mmap_size` goes back to 0 at the first
  use of the file, as SQLite does where the system cannot map files. Results are
  the same. A larger `PRAGMA cache_size` wins part of the speed back for
  lookups, not for full scans.

## Other processes and other SQLite programs

The crates lock files with what Rust's standard library has, because SQLite's
own locks need `unsafe` code. That has a price:

- **One process uses a database file at a time.** While a connection has a
  file open, another process with these crates gets "database is locked", also
  when nothing is being read or written.
- **To share a file between processes, open it with the `unix` VFS**
  (`file:app.db?vfs=unix`) or read-only, in every process, and have no other
  connection of your process use it in the default way at the same time. Then
  the others can use it between your transactions.
- **A database in WAL mode cannot be shared between processes at all**, not with
  `vfs=unix` and not with `byte_range_locks`. Use another journal mode for a
  file that several processes use. A program may set WAL deep in its code, and
  its tests may never open a file from two processes: search it for `journal_mode`.
  To change a file that is in WAL mode, run `PRAGMA journal_mode = DELETE` once
  while no other process has it open, take the pragma for WAL out of the
  program, and open the file with `vfs=unix` in every process.
- Without `byte_range_locks` the lock is on the whole file, and a connection
  that can write takes it for itself even to read. So processes read at the
  same time only if they opened the file read-only, and a writer gets "database
  is locked" as long as the reads of other processes overlap, where SQLite lets
  it go first. Try again, or use `byte_range_locks`.
- **Other SQLite programs** (the `sqlite3` tool, Python, anything with SQLite's
  C library) do not see these locks on [Linux](#linux) and [Windows](#windows).
  They are kept out in other ways there. macOS does not have that problem.

What a second program can do, by how your program opened the file (Linux):

| Your program | `sqlite3`, while you are idle | `sqlite3`, during your write |
| --- | --- | --- |
| as usual | disk I/O error | disk I/O error |
| `vfs=unix` | reads and writes | disk I/O error |
| `byte_range_locks` | database is locked | database is locked |
| `byte_range_locks` and `vfs=unix` | reads and writes | reads; a write is told "database is locked", as with SQLite |
| any of them, in WAL mode | refused | refused |

### Linux

While a connection uses a database, the name of its journal (`app.db-journal`)
is a folder. Another SQLite program takes that for a journal it cannot read and
gives up with "disk I/O error" ("unable to open database file" where it writes
to a file that has no pages yet). The crate's own journal is a file in that
folder. A file that another program has locked when a connection asks for it,
also only to read, is refused: "database is locked".

**Do not share a database between containers**, or between a container and its
host, without `byte_range_locks`. Neither side is told that the other uses the
file, and it can be damaged. Do not mount a database file alone into a container
(`-v app.db:/app.db`), with or without the feature: what SQLite keeps beside the
file is not shared then. Mount its folder. A container that keeps a database to
itself is fine.

#### The folder can stay behind

If your program is killed, or ends with a connection open (one in a `static`, or
by `std::process::exit`), the folder stays until one of these crates opens the
file and closes it again. It can also stay when two processes read a file, both
opened read-only, and the one that ends last may not write to the folder of the
database. And it can stay after a connection was closed, if a read or a write of
a file failed before (a full or a broken disk). Other SQLite programs get "disk
I/O error" until then; no data is lost
([#230](https://github.com/timur-shaikhulin/ox-sqlite/issues/230)). Close your
connections before the program ends. To use the file with another program first,
when no program has it open, in its folder:

```sh
rmdir app.db-journal
mv app.db-journal/* app.db-hot && rm -d app.db-journal && mv app.db-hot app.db-journal
rmdir "$(readlink app.db-journal)" && rm app.db-journal
```

Each of the three does nothing where it does not fit. The first is for an empty
folder. The second gives a journal in it the name that SQLite looks for: it is
needed to repair the database, so do not delete it. The third is for a link to
an empty folder, `app.db-ox-jrn0`, which a kill can leave. If there is a folder
after that, open the database with this crate.

- "Permission denied": `chmod u+x app.db-journal` first.
- "Unable to open database file", from this crate too: `chmod u+rw
  app.db-journal`, if that is a file, as the user who owns it. A program that was
  killed while it took over another program's journal leaves it so.

#### Copies, backups and restores

- After a crash, copy, rename or restore a database together with its
  `app.db-journal`, as SQLite asks for. Use `cp -r`: it may be a folder.
- To put a backup in the place of a database, delete the database and its
  `app.db-journal` first, with `rm -r` (`remove_dir_all`), or move both away.
  `rm -f` and `remove_file` do not delete a folder, and after a crash the old
  database's journal is in it.
- "Disk I/O error" from this crate, with nothing changed, means that the folder
  does not fit the database:
  - Several files in the folder: crashed states of the database were mixed by
    copying. Move the database and its folder away together, then put the copy
    you want in their place, with its own folder.
  - One file in the folder: the database is an older state than that journal. If
    you put a backup there, move the folder away. If it is the crashed database
    itself (the power went with `synchronous=OFF`), it needs the journal: the
    second of the three lines above.
- As in SQLite, it is not always noticed that a database and a journal do not
  belong together: not after a crash in the first transaction of a new file, not
  with every copy that was made while the database was in use, and with musl not
  where a new file has the old one's number and as many changes or more. To copy
  a database that is in use, use `Connection::backup` or `VACUUM INTO`.
- A program that copies the files beside a database in use one by one, or wants
  only regular files there, meets the folder.
- Do not remove the folder while the database is open. The crate makes it again
  before it writes, but another program may come in between. In WAL mode
  `PRAGMA journal_mode` may say "database is locked" after that, until a
  connection has written.

#### What is left without `byte_range_locks`

Another SQLite program can still
lose a commit, or have it lost by this crate, without an error:

- When another program was killed in a transaction, this crate takes its journal
  over. A program run by root that comes in just then can lose a commit. So can
  any program where the file system has no permissions (FAT), or where the
  journal belongs to another user.
- A program that writes to a file without pages with `journal_mode=MEMORY` or
  `OFF` is not kept out. A transaction that had begun here fails after that, and
  nothing is lost: begin it again (after "database is locked", roll it back
  first; after "disk I/O error", if the program came during the commit, it is
  gone already). One of the two commits is lost only if the program comes right between
  this crate's last look and its first write to the file; or during the commit,
  and yours is killed before it has looked; or in `locking_mode=EXCLUSIVE`,
  after a large first transaction was rolled back.
- In a folder your program may not write to, the folder cannot be made: there
  another program is refused only if it has the file locked first.

#### Other differences on Linux

- A connection opened read-only, or with `vfs=unix`, has the folder only while
  it reads or writes, and pays for it at each transaction, more than a short
  read costs (some 0.1 ms). Put many short reads into one `BEGIN` ... `COMMIT`,
  or use `byte_range_locks`. Others are kept out only meanwhile.
- With `journal_mode=TRUNCATE` or `PERSIST` no journal is left beside the
  database after the last connection is closed, and with `vfs=unix` none is kept
  between transactions either. In a folder where your program may not make
  files, a kept journal is what lets it write: do not open such a database with
  this crate as another user.
- The folder takes a file descriptor: a database holds two while it is in use,
  where SQLite holds one, and four in WAL mode, where SQLite holds three. With
  only one or two left, the first statement on a database fails at once with
  "disk I/O error" (3850), where SQLite can still read. Raise the limit
  (`ulimit -n`) or close files ([#110](https://github.com/timur-shaikhulin/ox-sqlite/issues/110)).
- If another SQLite program was killed in a transaction, and the time of the
  database's last change is a whole second (some file systems keep no finer
  times), the first statement waits up to about 2 seconds after that change. With
  a busy timeout of 0 it gets "database is locked" instead: try again, or keep the
  timeout ([#263](https://github.com/timur-shaikhulin/ox-sqlite/issues/263)).
- The default VFS is `unix-excl`, not `unix`. It matters for a shared in-memory
  database whose name gives a VFS: `file:q?vfs=unix&mode=memory&cache=shared` is
  another database than the same name without `vfs=unix`. Write the name the
  same way everywhere ([#257](https://github.com/timur-shaikhulin/ox-sqlite/issues/257)).

Versions 0.2.23 to 0.2.26 of oxlift kept other programs out by a link in the
same place, which could damage or lose data after a kill and beside other
programs. Files they left are understood. Do not use one of them and a newer
version on the same file at the same time.

### Windows

- **The whole file is locked** while a connection uses it, and Windows then lets
  no other program read a byte of it: other SQLite programs say "disk I/O
  error", and a copy fails. A connection opened read-only locks it only while it
  reads. To copy a database that is in use, use `Connection::backup` or
  `VACUUM INTO`.
- A connection that can write takes the file for itself, also to read. Processes
  with these crates read a file at the same time only if they opened it
  read-only.
- Within your program, a connection that can write gets "database is locked"
  while a read-only one that was opened before it is in the middle of reading.
  Not in WAL mode.
- A path of more than about 500 bytes cannot be opened. Names in Japanese or
  Chinese reach that at about 168 characters. Use a shorter folder; the whole path
  counts, also if you give a relative one
  ([#182](https://github.com/timur-shaikhulin/ox-sqlite/issues/182)).
- Opening a file and each write take longer the more files the process has open:
  about 1 ms more for a write beside 100, 4 ms beside 400.
- The time zone is the one at the first use. The crate asks for it once, by
  starting Windows' own program `tzutil`. Where that is missing, local time is an
  error ("local time unavailable"); set `TZ` then, to a name such as
  `Europe/Berlin`.
- With `ox-sqlite` used directly: after a crash while a transaction over
  attached files was being committed, open the files with this crate first,
  which rolls all of them back. Another SQLite program gets "disk I/O error"
  until then.

### The feature `byte_range_locks`

```toml
ox-rusqlite = { version = "0.2", features = ["byte_range_locks"] }
```

It turns SQLite's own locks on, on Linux and Windows. **Take it if other SQLite
programs write to the same database, or if containers share it**: every program
then sees the others' locks, and the lost commits above do not happen. On
Linux there is no folder, and on Windows the file can be copied while it is
open.

It does not by itself let the others in. As usual, a file that is open belongs
to one process, and the others are told "database is locked". To use it at the
same time, open it with `vfs=unix` too:

```rust,ignore
let db = Connection::open("file:app.db?vfs=unix")?;
```

Then processes share it as with SQLite, in every journal mode but WAL.

Its price: it brings in the crate `nix` on Linux, and `file-guard` with `winapi`
on Windows, which have `unsafe` code. The crates themselves still have none.
macOS does not need it.

## Connections of one process

Any number of connections can use a file, or attach it, in WAL mode too. Each
connection has an instance of SQLite of its own, and they work at the same time
and wait for each other's locks, as SQLite's connections do.

- **Some connections share an instance and take turns**, one call at a time:
  those that share a database in memory by its name, or the cache of a file
  (`cache=shared`); and all connections to one file where the process may not
  set much memory aside (`ulimit -v`, `vm.overcommit_memory=2`, and on Windows
  beyond 32 connections). A function, hook or other callback of yours runs in
  the middle of such a call, so there it must not use, nor wait for a thread
  that uses, another connection that shares the instance: both would wait for
  ever.
- **A shared in-memory database lives in one instance**, that of the connection
  which uses its name first (`file:m?mode=memory&cache=shared`,
  `file:/m?vfs=memdb`, `file::memory:?cache=shared`). A connection with another
  main database that attaches or opens it gets an error ("the shared in-memory
  database ... is in use", `SQLITE_CANTOPEN`) until the first has detached or
  closed it. To share one beside a file, open it by its name in each connection
  and attach the file to that. With `ox-sqlite` used directly, or an `ATTACH`
  made through `capi()`, there is no error: a second `Library` gets an empty
  database of its own.
- **In WAL mode each connection has three files open** (on Linux also the
  [folder](#other-differences-on-linux), so four descriptors), also one that attaches
  the file, where SQLite's connections in one process share the third. Allow for
  that in `ulimit -n` ([#174](https://github.com/timur-shaikhulin/ox-sqlite/issues/174)).
- **A writer that does not wait is refused more often** than by SQLite in C, in
  WAL mode beside threads that read without a pause (some percent of its writes,
  where C had half a percent). Keep a busy timeout (the default is 5 seconds).
- **What SQLite keeps for the whole process belongs to one instance.**
  `PRAGMA temp_store_directory` holds for that connection only. To set the
  directory of temporary files for all, set the environment variable
  `SQLITE_TMPDIR` (on Windows `TMP`) before the first connection is opened.

## Memory

The engine works in a memory of its own, one for each instance.

- **4 GiB at most for each connection**, its databases in memory included.
- **Address space.** On Linux and macOS each connection sets aside up to 4 GiB
  of addresses and uses only what it needs. A limit on addresses (`ulimit -v`)
  or `vm.overcommit_memory=2` counts all of it: then the connections of a file
  share an instance.
- **With some allocators, memory starts small and is real.** So it is with a
  `#[global_allocator]` that writes the zeros of a large block itself, as the
  crate mimalloc did to 0.1.48 at least (noticed on Linux, not on macOS), and
  with one that overwrites what is freed, such as zeroizing-alloc. All 4 GiB
  would be real memory then. So a connection starts with 128 MiB, down to
  32 MiB the more there are, all of it in use from the start: 128 connections
  take some 4 GB. It grows between calls, with the same consequence for a large
  statement as on Windows, below. A database in memory takes two to four times
  its size. After a `DELETE` and `VACUUM` most of that is given back, at times
  only by a call half a minute later. Take mimalloc 0.1.52 or newer;
  `cargo tree -i mimalloc` shows whether a crate of yours brings it. The
  system's allocator, jemalloc and snmalloc do not do that.
- **On Windows memory starts small.** A connection to a file starts with
  256 MiB, the more there are the less, down to 32 MiB; one to a database in
  memory with 64 to 512 MiB. It grows between calls, not in one, so a single
  statement cannot use more than is left when it starts. One that needs more
  fails with "out of memory"; tried again, it has more. As where SQLite has no
  memory, that can end the open transaction, undone, also if the statement only
  reads: ask `is_autocommit()` after it. So try such a statement a second time,
  split large writes, and leave `temp_store` and `cache_size` as they are
  ([#177](https://github.com/timur-shaikhulin/ox-sqlite/issues/177)). The same holds on a machine with less
  than 8 GB and under a limit on addresses.

## Files

- **One name per open WAL file.** A file in WAL mode that is open is refused by
  another name (a hard link), and by its new name after it was renamed: "unable
  to open database file" (`SQLITE_CANTOPEN`). SQLite accepts it and can damage
  the file, because each name has a log of its own. A symbolic link is the same
  name and works. If a `-wal` file is left when the last connection closes, open
  the file by its first name once, which copies the log into it, before you use
  the other name.
- **A WAL database deleted and made anew** under the same name while a
  connection to it is open gets "disk I/O error" (`SQLITE_IOERR_LOCK`) until the
  old connection is closed, if `app.db-wal` and `app.db-shm` were left; SQLite
  goes on. Close the connections first, or delete all three files together ([#216](https://github.com/timur-shaikhulin/ox-sqlite/issues/216)).
- **A WAL database deleted while it is open** can refuse later writes on Linux:
  "database is locked", after the whole busy timeout. So it is if the database
  or its log has another hard link, or if another program has it open too.
  Otherwise writes go on as in SQLite: into the deleted file, and they are lost
  when the last connection closes. Close the connections before you delete the
  files.
- **WAL needs a folder that can be written**, as in SQLite: a file in WAL mode
  has a `-shm` file beside it, and where that cannot be made even a read fails
  (`SQLITE_READONLY`, or `SQLITE_CANTOPEN` if a log was left there).
- **`readonly_shm=1` beside a connection that writes.** A WAL database attached
  with it (`file:app.db?readonly_shm=1`) can only be read; a write gets "attempt to
  write a readonly database", where SQLite writes if the process has the file open
  for writing already. Leave the parameter out to write ([#175](https://github.com/timur-shaikhulin/ox-sqlite/issues/175)).
- **A WAL database always has a `-shm` file** while it is open, also with
  `vfs=unix-excl` in its name, where SQLite makes none. If the last connection to
  close is read-only, that file stays, with the `-wal` file. Keep them: the next
  connection that can write takes both away when it closes
  ([#247](https://github.com/timur-shaikhulin/ox-sqlite/issues/247)).
- **A changed `TZ` is seen.** The date functions' `localtime` and `utc` use the
  environment variable `TZ` as it is at the call. With SQLite's C on Linux, a
  change while the program runs has no effect.

## `fork` and crashes

- **Open a database after `fork`, not before.** A child that is forked while a
  connection is open shares its lock: if the parent ends without closing, others
  get "database is locked" until the child ends. Close the connection before
  the parent ends, or the inherited files in the child.
  `std::process::Command` is not affected. As SQLite says, do not use the
  parent's connection in the child: it may be refused.
- **Core dumps.** Where systemd-coredump collects them, a crash takes about
  10 seconds for each open connection, because all of the addresses set aside
  are written out: some minutes for a pool of 20, and the files can stay locked
  meanwhile. `LimitCORE=0` for the service avoids it, without a dump.

## Deep SQL and the stack

- In a debug build, SQL with an expression nested more than about 300 levels
  deep can overflow a thread's usual stack of 2 MB, which ends the program. Give
  the thread more stack, or build the engine with `opt-level = 1`:
  `[profile.dev.package.ox-sqlite]` in your `Cargo.toml`.
- A `LIKE` or `GLOB` pattern with many thousands of wildcards needs more stack
  than 2 MB: from about 8,000 of them it ends the program, SQLite's C from about
  twice as many. Where patterns come from outside, lower the limit:
  `set_limit(Limit::SQLITE_LIMIT_LIKE_PATTERN_LENGTH, 5000)`, or `sqlite3_limit`
  in `ox-sqlite`.

## Platforms and builds

- 64-bit little-endian targets only: Linux on x86-64 and ARM64, with glibc or
  musl; macOS on ARM64, not on Intel; Windows on x86-64, and on ARM64, which CI does not run. The
  others are refused at
  compile time.
- SQLite is translated once with a fixed set of options. Cargo features cannot
  change them, because they would need a new translation.
- The engine is about 23 MB of Rust. A first release build takes about a minute
  and some 2 GB of memory; later builds reuse it.

## What is not available

- **Extensions in C**: `load_extension` and everything that needs a C pointer.
  Functions, collations, virtual tables, VFSs and tokenizers are written in
  Rust.
- **Encryption** (SQLCipher).
- **In `ox-sqlite`, a few callbacks:** an FTS5 function gets a value of
  `xSetAuxdata` back as a handle only, so keep Rust data in the closure. No
  closure can be given for SQLite's error log (`SQLITE_CONFIG_LOG`), a virtual
  table's `xFindFunction`, a VFS's `xSetSystemCall` and `xDlSym`, and an R-Tree
  query's `xDelUser`.
- **In `ox-rusqlite`:** raw pointers, the error log and a few more, listed in
  [ox-rusqlite.md](ox-rusqlite.md#differences-from-rusqlite).
