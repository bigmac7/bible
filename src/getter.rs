use crate::db::conn;
use crate::errors::AppError;
use rusqlite::{params, Connection, TransactionBehavior};

fn get_book_id(translation: &str, book: &str) -> Result<i32, AppError> {
    let con = conn()?;
    let table_name = format!("{}_books", translation.to_uppercase());
    let sql = format!("SELECT id FROM {} WHERE LOWER(name) = LOWER(?)", table_name);
    let mut stmt = con.prepare(&sql)?;
    let book_id_result = stmt.query_row([book], |row| row.get(0));
    match book_id_result {
        Ok(id) => Ok(id),
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            Err(AppError::NotFound(format!("book '{}'", book)))
        }
        Err(e) => Err(e.into()),
    }
}

// Upstream databases repeat every verse several times. With MIN(rowid), SQLite takes `text` from
// the first copy; DISTINCT isn't enough, as some copies differ in spacing.
pub fn get_verse(
    translation: &str,
    book: &str,
    chapter: i32,
    verse: i32,
) -> Result<Vec<String>, AppError> {
    let con = conn()?;
    let book_id = get_book_id(translation, book)?;
    let table_name = format!("{}_verses", translation.to_uppercase());
    let sql = format!(
        "SELECT text, MIN(rowid) FROM {} WHERE book_id = ? AND chapter = ? AND verse = ?
         GROUP BY verse ORDER BY verse",
        table_name
    );
    let mut stmt = con.prepare(&sql)?;
    let rows = stmt.query_map(params![book_id, chapter, verse], |row| row.get(0))?;
    let mut data = Vec::new();
    for row in rows {
        data.push(row?);
    }
    Ok(data)
}

pub fn get_available_translations() -> Result<Vec<String>, AppError> {
    let con = conn()?;
    let mut stmt =
        con.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name LIKE '%_verses'")?;
    let rows = stmt.query_map([], |row| {
        let table_name: String = row.get(0)?;
        Ok(table_name.replace("_verses", ""))
    })?;
    let mut data = Vec::new();
    for row in rows {
        data.push(row?);
    }
    Ok(data)
}

pub fn get_chapter(translation: &str, book: &str, chapter: i32) -> Result<Vec<String>, AppError> {
    let con = conn()?;
    let book_id = get_book_id(translation, book)?;
    let table_name = format!("{}_verses", translation.to_uppercase());
    let sql = format!(
        "SELECT text, MIN(rowid) FROM {} WHERE book_id = ? AND chapter = ?
         GROUP BY verse ORDER BY verse",
        table_name
    );
    let mut stmt = con.prepare(&sql)?;
    let rows = stmt.query_map(params![book_id, chapter], |row| row.get(0))?;
    let mut data = Vec::new();
    for row in rows {
        data.push(row?);
    }
    Ok(data)
}

/// Finds verses containing every word of `text`, best matches first.
/// Returns up to `limit` formatted verses and the total number of matches.
pub fn search(translation: &str, text: &str, limit: u32) -> Result<(Vec<String>, usize), AppError> {
    let mut con = conn()?;
    let translation = get_available_translations()?
        .into_iter()
        .find(|t| t.eq_ignore_ascii_case(translation))
        .ok_or_else(|| AppError::NotFound(format!("translation '{}'", translation)))?;

    // Quoting each word makes FTS5 treat operators and punctuation as plain text.
    let query = text
        .split_whitespace()
        .map(|word| format!("\"{}\"", word.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" ");
    if query.is_empty() {
        return Ok((Vec::new(), 0)); // FTS5 rejects an empty query
    }

    let index = ensure_search_index(&mut con, &translation)?;
    let total = con.query_row(
        &format!("SELECT COUNT(*) FROM \"{index}\" WHERE \"{index}\" MATCH ?"),
        [&query],
        |row| row.get(0),
    )?;
    let mut stmt = con.prepare(&format!(
        "SELECT book || ' ' || chapter || ':' || verse || ' ' || TRIM(text)
         FROM \"{index}\" WHERE \"{index}\" MATCH ? ORDER BY rank, rowid LIMIT ?"
    ))?;
    let verses = stmt
        .query_map(params![query, limit], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok((verses, total))
}

/// Returns the name of the translation's search index, building it on first use so that
/// databases from before search existed work too. The verses themselves are only read.
fn ensure_search_index(con: &mut Connection, translation: &str) -> Result<String, AppError> {
    let index = format!("{}_search", translation);
    let exists = |con: &Connection| {
        con.prepare("SELECT 1 FROM sqlite_master WHERE name = ?")?
            .exists([&index])
    };
    if exists(con)? {
        return Ok(index);
    }

    // Taking the write lock first stops two processes from both building the index.
    let tx = con.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !exists(&tx)? {
        // Upstream databases repeat every verse several times, so index only the first copy.
        tx.execute_batch(&format!(
            "CREATE VIRTUAL TABLE \"{index}\" USING fts5(
                 text, book UNINDEXED, chapter UNINDEXED, verse UNINDEXED,
                 tokenize = 'unicode61 remove_diacritics 2'
             );
             INSERT INTO \"{index}\" (text, book, chapter, verse)
             SELECT v.text, b.name, v.chapter, v.verse
             FROM \"{translation}_verses\" v JOIN \"{translation}_books\" b ON b.id = v.book_id
             WHERE v.rowid IN (
                 SELECT MIN(rowid) FROM \"{translation}_verses\" GROUP BY book_id, chapter, verse
             )
             ORDER BY v.rowid;"
        ))?;
    }
    tx.commit()?;
    Ok(index)
}
