# Examples

The common tasks, each as short as the same task in C or with rusqlite.
Every file is a whole program; CI builds and runs each one on the crates
of this repository.

| Task | SQLite's own API (ox-sqlite) | rusqlite's API (ox-rusqlite) |
| --- | --- | --- |
| open a file in WAL mode with a busy timeout | [wal_busy_timeout.rs](ox-sqlite/wal_busy_timeout.rs) | [wal_busy_timeout.rs](ox-rusqlite/wal_busy_timeout.rs) |
| parameters by position and by name | [parameters.rs](ox-sqlite/parameters.rs) | [parameters.rs](ox-rusqlite/parameters.rs) |
| rows into structs | [rows_into_structs.rs](ox-sqlite/rows_into_structs.rs) | [rows_into_structs.rs](ox-rusqlite/rows_into_structs.rs) |
| a transaction | [transaction.rs](ox-sqlite/transaction.rs) | [transaction.rs](ox-rusqlite/transaction.rs) |
| connections across threads | [threads.rs](ox-sqlite/threads.rs) | [threads.rs](ox-rusqlite/threads.rs) |
| a function written in Rust, called from SQL | [user_function.rs](ox-sqlite/user_function.rs) | [user_function.rs](ox-rusqlite/user_function.rs) |
| a blob read and written in place | [blob.rs](ox-sqlite/blob.rs) | [blob.rs](ox-rusqlite/blob.rs) |
| a backup | [backup.rs](ox-sqlite/backup.rs) | [backup.rs](ox-rusqlite/backup.rs) |
| a database as bytes, and back | [serialize.rs](ox-sqlite/serialize.rs) | [serialize.rs](ox-rusqlite/serialize.rs) |
| full-text search | the same SQL | [full_text_search.rs](ox-rusqlite/full_text_search.rs) |
| JSON in a column | the same SQL | [json.rs](ox-rusqlite/json.rs) |

Run one from this folder:

```sh
cargo run --release --example ox-rusqlite-transaction
cargo run --release --example ox-sqlite-transaction
```

The ox-rusqlite examples say `use ox_rusqlite as rusqlite;` and are
otherwise what a rusqlite user writes.
