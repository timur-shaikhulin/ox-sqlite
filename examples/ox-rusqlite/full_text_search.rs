//! Full-text search with FTS5: the best matches first, with the words marked.
use ox_rusqlite as rusqlite;

use rusqlite::{Connection, Result};

fn main() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    conn.execute_batch("CREATE VIRTUAL TABLE note USING fts5(title, body)")?;
    let mut insert = conn.prepare("INSERT INTO note VALUES (?1, ?2)")?;
    insert.execute(["bread", "flour, water, salt and time"])?;
    insert.execute(["soup", "water, carrots and more water"])?;
    insert.execute(["salad", "leaves and oil"])?;

    let mut search = conn.prepare("SELECT title, highlight(note, 1, '[', ']') FROM note WHERE note MATCH ?1 ORDER BY rank")?;
    let found = search.query_map(["water"], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let found: Vec<(String, String)> = found.collect::<Result<_>>()?;
    for (title, body) in &found {
        println!("{title}: {body}");
    }
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].0, "soup");
    Ok(())
}
