//! sqlbench: the benchmarks of the comparison of SQLite-compatible engines
//! (libs/sqlite/compare/compare.sh, docs/history/compare-2026-12.md), one binary per engine.
//!
//!   sqlbench speedtest1 [--size N] [--memdb] [--verify] [--skip N,..] [DB]
//!       speedtest1's `main` test set (src/speedtest1.rs)
//!   sqlbench query DB FILE.sql
//!       one query on DB, read-only: "ok SECONDS ROWS HASH" or "error MESSAGE"
//!       (HASH: FNV-1a over the values: integers in decimal, reals as C's
//!       %.6e, text and blobs as bytes, NULL as a mark)
mod engine;
mod speedtest1;

use engine::{Db, V};
use std::time::Instant;

/// The end of the first statement of `s` (after its `;`, or the end):
/// quotes, comments and CREATE TRIGGER's BEGIN ... END respected.
pub(crate) fn split_first(s: &str) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    let trigger = s.trim_start().get(..14).is_some_and(|p| p.eq_ignore_ascii_case("CREATE TRIGGER"))
        || s.trim_start().get(..19).is_some_and(|p| p.eq_ignore_ascii_case("CREATE TEMP TRIGGER"));
    let upper = s.to_ascii_uppercase();
    while i < b.len() {
        match b[i] {
            q @ (b'\'' | b'"' | b'`') => {
                i += 1;
                while i < b.len() && b[i] != q {
                    i += 1;
                }
            }
            b'[' => {
                while i < b.len() && b[i] != b']' {
                    i += 1;
                }
            }
            b'-' if b.get(i + 1) == Some(&b'-') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                    i += 1;
                }
                i += 1;
            }
            b';' if !trigger || upper[..i].trim_end().ends_with("END") => return i + 1,
            _ => {}
        }
        i += 1;
    }
    b.len()
}

fn c_exp(f: f64) -> String {
    let s = format!("{:.6e}", f);
    match s.split_once('e') {
        Some((m, e)) => {
            let (sign, d) = if let Some(d) = e.strip_prefix('-') { ('-', d) } else { ('+', e) };
            format!("{m}e{sign}{d:0>2}")
        }
        None => s,
    }
}

fn query(db_path: &str, file: &str) -> i32 {
    let sql = std::fs::read_to_string(file).expect("the query file");
    let mut db = match engine::open(Some(db_path), true) {
        Ok(d) => d,
        Err(e) => {
            println!("error open: {e}");
            return 1;
        }
    };
    let sql = sql.trim().trim_end_matches(';').to_string();
    let t0 = Instant::now();
    let rows = match db.run(&sql, &[], true) {
        Ok(r) => r,
        Err(e) => {
            println!("error {}", e.replace('\n', " "));
            return 1;
        }
    };
    let t = t0.elapsed().as_secs_f64();
    let mut h: u64 = 1469598103934665603;
    let mut mix = |b: &[u8]| {
        for &x in b {
            h ^= x as u64;
            h = h.wrapping_mul(1099511628211);
        }
    };
    for row in &rows {
        for v in row {
            match v {
                V::Int(i) => mix(i.to_string().as_bytes()),
                V::Real(f) => mix(c_exp(*f).as_bytes()),
                V::Null => mix(b"\x01N"),
                V::Text(t) => mix(t.as_bytes()),
                V::Blob(b) => mix(b),
            }
            mix(b"\0");
        }
    }
    println!("ok {t:.3} {} {h:016x}", rows.len());
    if std::env::var_os("SQLBENCH_DUMP").is_some() {
        for row in &rows {
            println!("{row:?}");
        }
    }
    0
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("speedtest1") => speedtest1::main(a[2..].to_vec()),
        Some("query") if a.len() == 4 => std::process::exit(query(&a[2], &a[3])),
        _ => {
            eprintln!("usage: sqlbench speedtest1 [OPTIONS] [DB] | sqlbench query DB FILE.sql   ({})", engine::name());
            std::process::exit(2)
        }
    }
}
