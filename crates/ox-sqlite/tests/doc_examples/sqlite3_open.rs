// A test of this crate, from oxlift (https://github.com/timur-shaikhulin/oxlift), copied here by it. Do not edit.
// SPDX-License-Identifier: MIT OR Apache-2.0
use ox_sqlite::*;

fn main() -> Result<()> {
    let mut lib = Library::new();
    let db = lib.sqlite3_open(":memory:")?;
    lib.sqlite3_exec(db, "CREATE TABLE t(x)", None)?;
    lib.sqlite3_close(db)?;
    Ok(())
}
