//! One interface over every engine compared (libs/sqlite/compare, docs/history/compare-2026-12.md).
//! Exactly one feature `e_<engine>` is on per build.

/// A value bound or read.
#[derive(Clone, Debug)]
pub enum V {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

/// The calls the benchmarks make. A prepared statement is cached by its SQL
/// text where the engine's API can prepare once and bind again (speedtest1
/// reuses one statement for every iteration of a test).
pub trait Db {
    /// Run a script of statements, stepping each to its end (rows discarded).
    fn exec(&mut self, sql: &str) -> Result<(), String>;
    /// Run one statement with its parameters; the rows when `rows` is set.
    fn run(&mut self, sql: &str, params: &[V], rows: bool) -> Result<Vec<Vec<V>>, String>;
}

/// The engine's name and version, as the report prints it.
pub fn name() -> &'static str {
    env!("SQLBENCH_ENGINE")
}

// ---------------------------------------------------------------- rusqlite's API
// SQLite's C (rusqlite), ox-sqlite (ox-rusqlite) and FrankenSQLite's blocking
// API (rusqlite's shape) share one implementation.
macro_rules! rusqlite_like {
    ($m:path, $conn:ty, $open:expr, $mem:expr) => {
        use $m as r;
        pub struct Conn(pub $conn);
        pub fn open(path: Option<&str>, read_only: bool) -> Result<Conn, String> {
            let c = match path {
                Some(p) if read_only => $open(p, true),
                Some(p) => $open(p, false),
                None => $mem(),
            };
            c.map(Conn).map_err(|e| e.to_string())
        }
        fn to_sql(v: &V) -> r::types::Value {
            match v {
                V::Null => r::types::Value::Null,
                V::Int(i) => r::types::Value::Integer(*i),
                V::Real(f) => r::types::Value::Real(*f),
                V::Text(t) => r::types::Value::Text(t.clone()),
                V::Blob(b) => r::types::Value::Blob(b.clone()),
            }
        }
        impl Db for Conn {
            fn exec(&mut self, sql: &str) -> Result<(), String> {
                // statement by statement, every row stepped (as sqlite3_exec)
                let mut rest = sql.trim();
                while !rest.is_empty() {
                    let end = crate::split_first(rest);
                    let one = rest[..end].trim();
                    if !one.is_empty() && one != ";" {
                        let mut st = self.0.prepare(one).map_err(|e| format!("{e}: {one}"))?;
                        let mut rows = st.query([]).map_err(|e| format!("{e}: {one}"))?;
                        while rows.next().map_err(|e| format!("{e}: {one}"))?.is_some() {}
                    }
                    rest = rest[end..].trim_start();
                }
                Ok(())
            }
            fn run(&mut self, sql: &str, params: &[V], want: bool) -> Result<Vec<Vec<V>>, String> {
                let mut st = self.0.prepare_cached(sql).map_err(|e| e.to_string())?;
                let n = st.column_count();
                let ps: Vec<r::types::Value> = params.iter().map(to_sql).collect();
                let mut rows = st.query(r::params_from_iter(ps.iter())).map_err(|e| e.to_string())?;
                let mut out = Vec::new();
                while let Some(row) = rows.next().map_err(|e| e.to_string())? {
                    if !want {
                        continue;
                    }
                    let mut vs = Vec::with_capacity(n);
                    for i in 0..n {
                        vs.push(match row.get_ref(i).map_err(|e| e.to_string())? {
                            r::types::ValueRef::Null => V::Null,
                            r::types::ValueRef::Integer(i) => V::Int(i),
                            r::types::ValueRef::Real(f) => V::Real(f),
                            r::types::ValueRef::Text(t) => V::Text(String::from_utf8_lossy(t).into_owned()),
                            r::types::ValueRef::Blob(b) => V::Blob(b.to_vec()),
                        });
                    }
                    out.push(vs);
                }
                Ok(out)
            }
        }
    };
}

#[cfg(feature = "e_c")]
mod imp {
    use super::*;
    rusqlite_like!(
        rusqlite,
        rusqlite::Connection,
        |p: &str, ro: bool| if ro {
            rusqlite::Connection::open_with_flags(p, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        } else {
            rusqlite::Connection::open(p)
        },
        rusqlite::Connection::open_in_memory
    );
}

#[cfg(feature = "e_ox")]
mod imp {
    use super::*;
    rusqlite_like!(
        ox_rusqlite,
        ox_rusqlite::Connection,
        |p: &str, ro: bool| if ro {
            ox_rusqlite::Connection::open_with_flags(p, ox_rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        } else {
            ox_rusqlite::Connection::open(p)
        },
        ox_rusqlite::Connection::open_in_memory
    );
}

#[cfg(feature = "e_fsqlite")]
mod imp {
    use super::*;
    rusqlite_like!(
        fsqlite::blocking,
        fsqlite::blocking::Connection,
        |p: &str, ro: bool| if ro {
            fsqlite::blocking::Connection::open_with_flags(p, fsqlite::blocking::OpenFlags::SQLITE_OPEN_READ_ONLY)
        } else {
            fsqlite::blocking::Connection::open(p)
        },
        fsqlite::blocking::Connection::open_in_memory
    );
}

// ---------------------------------------------------------------- Turso (async)
#[cfg(feature = "e_turso")]
mod imp {
    use super::*;
    use std::collections::HashMap;
    pub struct Conn {
        rt: tokio::runtime::Runtime,
        _db: turso::Database,
        c: turso::Connection,
        cache: HashMap<String, turso::Statement>,
    }
    pub fn open(path: Option<&str>, read_only: bool) -> Result<Conn, String> {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        let db = rt
            // the features speedtest1 uses that Turso keeps behind a flag:
            // VACUUM (test 200), WITHOUT ROWID tables (test 500)
            .block_on(
                turso::Builder::new_local(path.unwrap_or(":memory:"))
                    .read_only(read_only)
                    .experimental_vacuum(true)
                    .experimental_without_rowid(true)
                    .build(),
            )
            .map_err(|e| e.to_string())?;
        let c = db.connect().map_err(|e| e.to_string())?;
        Ok(Conn { rt, _db: db, c, cache: HashMap::new() })
    }
    fn to_t(v: &V) -> turso::Value {
        match v {
            V::Null => turso::Value::Null,
            V::Int(i) => turso::Value::Integer(*i),
            V::Real(f) => turso::Value::Real(*f),
            V::Text(t) => turso::Value::Text(t.clone()),
            V::Blob(b) => turso::Value::Blob(b.clone()),
        }
    }
    impl Db for Conn {
        fn exec(&mut self, sql: &str) -> Result<(), String> {
            let mut rest = sql.trim();
            while !rest.is_empty() {
                let end = crate::split_first(rest);
                let one = rest[..end].trim().to_string();
                if !one.is_empty() && one != ";" {
                    self.run(&one, &[], false).map_err(|e| format!("{e}: {one}"))?;
                }
                rest = rest[end..].trim_start();
            }
            Ok(())
        }
        fn run(&mut self, sql: &str, params: &[V], want: bool) -> Result<Vec<Vec<V>>, String> {
            if !self.cache.contains_key(sql) {
                let st = self.rt.block_on(self.c.prepare(sql)).map_err(|e| e.to_string())?;
                self.cache.insert(sql.to_string(), st);
            }
            let st = self.cache.get_mut(sql).unwrap();
            let ps = turso::params::Params::Positional(params.iter().map(to_t).collect());
            self.rt.block_on(async {
                let mut rows = st.query(ps).await.map_err(|e| e.to_string())?;
                let mut out = Vec::new();
                while let Some(row) = rows.next().await.map_err(|e| e.to_string())? {
                    if !want {
                        continue;
                    }
                    let mut vs = Vec::new();
                    for i in 0..row.column_count() {
                        vs.push(match row.get_value(i).map_err(|e| e.to_string())? {
                            turso::Value::Null => V::Null,
                            turso::Value::Integer(i) => V::Int(i),
                            turso::Value::Real(f) => V::Real(f),
                            turso::Value::Text(t) => V::Text(t),
                            turso::Value::Blob(b) => V::Blob(b),
                        });
                    }
                    out.push(vs);
                }
                Ok(out)
            })
        }
    }
}

// ---------------------------------------------------------------- graphitesql
#[cfg(feature = "e_graphite")]
mod imp {
    use super::*;
    use graphitesql::exec::eval::Params;
    use graphitesql::{Connection, Value};
    pub struct Conn(Connection);
    pub fn open(path: Option<&str>, _read_only: bool) -> Result<Conn, String> {
        match path {
            Some(p) => Connection::open(p),
            None => Connection::open_memory(),
        }
        .map(Conn)
        .map_err(|e| e.to_string())
    }
    fn to_g(v: &V) -> Value {
        match v {
            V::Null => Value::Null,
            V::Int(i) => Value::Integer(*i),
            V::Real(f) => Value::Real(*f),
            V::Text(t) => Value::Text(t.as_str().into()),
            V::Blob(b) => Value::Blob(b.clone().into()),
        }
    }
    impl Db for Conn {
        fn exec(&mut self, sql: &str) -> Result<(), String> {
            let mut rest = sql.trim();
            while !rest.is_empty() {
                let end = crate::split_first(rest);
                let one = rest[..end].trim();
                if !one.is_empty() && one != ";" {
                    self.run(one, &[], false).map_err(|e| format!("{e}: {one}"))?;
                }
                rest = rest[end..].trim_start();
            }
            Ok(())
        }
        // graphitesql has no prepare step in its Rust API: each run parses again
        fn run(&mut self, sql: &str, params: &[V], want: bool) -> Result<Vec<Vec<V>>, String> {
            let t = sql.trim_start().as_bytes();
            let query = t.len() >= 6 && (t[..6].eq_ignore_ascii_case(b"SELECT") || t[..6].eq_ignore_ascii_case(b"PRAGMA"))
                || t.len() >= 4 && t[..4].eq_ignore_ascii_case(b"WITH");
            let mut p = Params::default();
            p.positional = params.iter().map(to_g).collect();
            if !query {
                self.0.execute_params(sql, &p).map_err(|e| e.to_string())?;
                return Ok(Vec::new());
            }
            let rows = self.0.query_params(sql, &p).map_err(|e| e.to_string())?.rows;
            if !want {
                return Ok(Vec::new());
            }
            Ok(rows
                .into_iter()
                .map(|r| {
                    r.into_iter()
                        .map(|v| match v {
                            Value::Null => V::Null,
                            Value::Integer(i) => V::Int(i),
                            Value::Real(f) => V::Real(f),
                            Value::Text(t) => V::Text(t.to_string()),
                            Value::Blob(b) => V::Blob(b.to_vec()),
                        })
                        .collect()
                })
                .collect())
        }
    }
}

pub use imp::{open, Conn};
