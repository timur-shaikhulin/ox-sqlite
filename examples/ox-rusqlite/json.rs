//! JSON in a column: a value read out, one changed, a list as rows.
use ox_rusqlite as rusqlite;

use rusqlite::{Connection, Result, params};

fn main() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    conn.execute_batch("CREATE TABLE user(id INTEGER PRIMARY KEY, data TEXT)")?;
    conn.execute("INSERT INTO user(data) VALUES (?1)", [r#"{"name": "Ada", "tags": ["admin", "staff"]}"#])?;

    let name: String = conn.query_row("SELECT data ->> '$.name' FROM user WHERE id = 1", [], |row| row.get(0))?;
    println!("name: {name}");

    conn.execute("UPDATE user SET data = json_set(data, '$.age', ?2) WHERE id = ?1", params![1, 36])?;
    let age: i64 = conn.query_row("SELECT data ->> '$.age' FROM user WHERE id = 1", [], |row| row.get(0))?;
    assert_eq!(age, 36);

    let mut stmt = conn.prepare("SELECT tag.value FROM user, json_each(user.data, '$.tags') AS tag WHERE user.id = ?1")?;
    let tags: Vec<String> = stmt.query_map([1], |row| row.get(0))?.collect::<Result<_>>()?;
    println!("tags: {tags:?}");
    assert_eq!(tags, ["admin", "staff"]);
    Ok(())
}
