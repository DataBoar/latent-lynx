//! Store local: rusqlite + sqlite-vec (sem servidor).

use crate::quati::EMBEDDING_DIM;
use rusqlite::{params, Connection};
use std::path::Path;

/// Abre (ou cria) o DB e garante schema + extensão sqlite-vec.
pub fn open(path: &Path) -> Result<Connection, String> {
    // Load sqlite-vec before opening connections that need vec0. The `unsafe` here is
    // necessary, not incidental (issue #6): registering a SQLite extension callback is
    // inherently an FFI function-pointer cast, there is no safe alternative API. See
    // issue #6 for the HITL review that accepted this.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe {
        // sqlite_vec::sqlite3_vec_init is declared by the sqlite-vec crate itself as a bare
        // `fn()`, but the real C symbol matches the sqlite3 auto-extension entry-point ABI
        // (db, err-message-out, api-routines) -> status. Annotate the transmute explicitly
        // (clippy::missing_transmute_annotations) so a signature drift on either side is a
        // compile error instead of a silent miscast that only breaks at runtime.
        rusqlite::ffi::sqlite3_auto_extension(Some(std::mem::transmute::<
            *const (),
            unsafe extern "C" fn(
                *mut rusqlite::ffi::sqlite3,
                *mut *mut std::os::raw::c_char,
                *const rusqlite::ffi::sqlite3_api_routines,
            ) -> std::os::raw::c_int,
        >(
            sqlite_vec::sqlite3_vec_init as *const ()
        )));
    }

    let conn = Connection::open(path).map_err(|e| format!("open db: {e}"))?;
    init_schema(&conn)?;
    Ok(conn)
}

fn init_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS documents (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            path TEXT NOT NULL UNIQUE,
            excerpt_hash TEXT NOT NULL,
            source_hash TEXT,
            updated_utc TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
        );
        "#,
    )
    .map_err(|e| format!("schema documents: {e}"))?;

    // vec0 virtual table — 384-d float embeddings keyed by document rowid.
    let vec_sql = format!(
        "CREATE VIRTUAL TABLE IF NOT EXISTS vec_documents USING vec0(
            document_id INTEGER PRIMARY KEY,
            embedding float[{EMBEDDING_DIM}]
        );"
    );
    conn.execute_batch(&vec_sql)
        .map_err(|e| format!("schema vec_documents (sqlite-vec): {e}"))?;

    Ok(())
}

/// Upsert path + excerpt_hash + vector (determinístico por path).
pub fn upsert(
    conn: &Connection,
    path: &str,
    excerpt_hash: &str,
    source_hash: Option<&str>,
    embedding: &[f32],
) -> Result<(), String> {
    if embedding.len() != EMBEDDING_DIM {
        return Err(format!(
            "embedding dim {} != expected {EMBEDDING_DIM}",
            embedding.len()
        ));
    }

    conn.execute(
        r#"
        INSERT INTO documents (path, excerpt_hash, source_hash)
        VALUES (?1, ?2, ?3)
        ON CONFLICT(path) DO UPDATE SET
            excerpt_hash = excluded.excerpt_hash,
            source_hash = excluded.source_hash,
            updated_utc = strftime('%Y-%m-%dT%H:%M:%fZ','now')
        "#,
        params![path, excerpt_hash, source_hash],
    )
    .map_err(|e| format!("upsert documents: {e}"))?;

    let document_id: i64 = conn
        .query_row(
            "SELECT id FROM documents WHERE path = ?1",
            params![path],
            |row| row.get(0),
        )
        .map_err(|e| format!("lookup document id: {e}"))?;

    // sqlite-vec accepts a blob of little-endian f32.
    let blob = f32_slice_to_le_bytes(embedding);

    // Replace vector row for this document_id.
    conn.execute(
        "DELETE FROM vec_documents WHERE document_id = ?1",
        params![document_id],
    )
    .map_err(|e| format!("delete old vec: {e}"))?;

    conn.execute(
        "INSERT INTO vec_documents (document_id, embedding) VALUES (?1, ?2)",
        params![document_id, blob],
    )
    .map_err(|e| format!("insert vec: {e}"))?;

    Ok(())
}

/// KNN search: top-K paths by L2 distance to `embedding` (sqlite-vec vec0 `MATCH` + `k`).
pub fn query(
    conn: &Connection,
    embedding: &[f32],
    top_k: usize,
) -> Result<Vec<(String, f64)>, String> {
    if embedding.len() != EMBEDDING_DIM {
        return Err(format!(
            "embedding dim {} != expected {EMBEDDING_DIM}",
            embedding.len()
        ));
    }
    if top_k == 0 {
        return Ok(Vec::new());
    }

    let blob = f32_slice_to_le_bytes(embedding);
    // sqlite-vec vec0 KNN (see https://alexgarcia.xyz/sqlite-vec/features/knn.html):
    // `WHERE embedding MATCH ? AND k = N` — not ORDER BY/LIMIT on the virtual table.
    let sql = r#"
        SELECT d.path, knn.distance
        FROM (
            SELECT document_id, distance
            FROM vec_documents
            WHERE embedding MATCH ?1 AND k = ?2
        ) AS knn
        INNER JOIN documents d ON d.id = knn.document_id
        ORDER BY knn.distance
    "#;

    let mut stmt = conn
        .prepare(sql)
        .map_err(|e| format!("prepare query: {e}"))?;

    let rows = stmt
        .query_map(params![blob, top_k as i64], |row| {
            let path: String = row.get(0)?;
            let distance: f64 = row.get(1)?;
            Ok((path, distance))
        })
        .map_err(|e| format!("query knn: {e}"))?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read knn row: {e}"))?);
    }
    Ok(out)
}

fn f32_slice_to_le_bytes(v: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(v.len() * 4);
    for f in v {
        out.extend_from_slice(&f.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embed::mock_vector;
    use tempfile::NamedTempFile;

    #[test]
    fn upsert_roundtrip() {
        let tmp = NamedTempFile::new().unwrap();
        let conn = open(tmp.path()).expect("open");
        let emb = mock_vector("hello");
        upsert(&conn, "a.txt", "deadbeef", Some("src1"), &emb).expect("upsert");
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM documents", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        // second upsert same path
        upsert(&conn, "a.txt", "cafebabe", Some("src1"), &emb).expect("upsert2");
        let n2: i64 = conn
            .query_row("SELECT COUNT(*) FROM documents", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n2, 1);
        let hash: String = conn
            .query_row(
                "SELECT excerpt_hash FROM documents WHERE path='a.txt'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(hash, "cafebabe");
    }

    #[test]
    fn query_knn_returns_nearest_path() {
        let tmp = NamedTempFile::new().unwrap();
        let conn = open(tmp.path()).expect("open");

        let hello = mock_vector("hello lynx sample CPF 000.000.000-00\n");
        let embeddings = mock_vector("second file about embeddings\n");
        upsert(&conn, "a.txt", "h1", None, &hello).expect("upsert a");
        upsert(&conn, "b.md", "h2", None, &embeddings).expect("upsert b");

        let query_vec = mock_vector("hello lynx sample");
        let hits = query(&conn, &query_vec, 2).expect("query");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].0, "a.txt");
        assert!(
            hits[0].1 <= hits[1].1,
            "nearest path must have smallest distance"
        );
    }

    #[test]
    fn query_sample_jsonl_excerpt_matches_indexed_path() {
        use crate::embed::Embedder;
        use crate::embed::MockEmbedder;
        use crate::quati::iter_jsonl;
        use sha2::{Digest, Sha256};
        use std::io::{BufReader, Cursor};

        let jsonl = include_str!("../fixtures/sample.jsonl");
        let tmp = NamedTempFile::new().unwrap();
        let conn = open(tmp.path()).expect("open");
        let embedder = MockEmbedder;

        let reader = BufReader::new(Cursor::new(jsonl.as_bytes()));
        for rec in iter_jsonl(reader, std::io::sink()) {
            let vector = embedder.embed(&rec.excerpt).expect("embed");
            let hash = hex::encode(Sha256::digest(rec.excerpt.as_bytes()));
            upsert(&conn, &rec.path, &hash, rec.source_hash.as_deref(), &vector).expect("upsert");
        }

        let query_vec = embedder.embed("hello lynx sample").expect("embed query");
        let hits = query(&conn, &query_vec, 3).expect("query");
        assert!(!hits.is_empty());
        assert_eq!(hits[0].0, "a.txt");
    }
}
