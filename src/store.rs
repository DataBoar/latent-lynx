//! Store local: rusqlite + sqlite-vec (sem servidor).

use crate::input::EMBEDDING_DIM;
use rusqlite::{params, Connection, OpenFlags};
use sha2::{Digest, Sha256};
use std::path::Path;

pub const CHUNK_STRATEGY_WHOLE_EXCERPT_V1: &str = "whole-excerpt-v1";
/// 2 adds `namespace` to both tables, and `corpus` and `source` to `documents` (ADR-0013).
pub const MANIFEST_SCHEMA_VERSION: i32 = 2;

const MISSING_MANIFEST: &str = "missing_index_manifest";

/// Metadata stored with each embedded document row.
#[derive(Debug, Clone, Default)]
pub struct DocumentUpsert {
    pub path: String,
    pub excerpt: String,
    pub excerpt_hash: String,
    pub source_hash: Option<String>,
    pub chunk_index: i32,
    pub parent_id: Option<String>,
    pub corpus: Option<String>,
    pub source: Option<String>,
    /// Same as the manifest. Repeated per row so that a foreign write cannot go unnoticed.
    pub namespace: Option<String>,
}

/// Filters inside one index (ADR-0013). `None` does not filter; a row without the label never
/// matches a filter on it.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Filters {
    pub corpus: Option<String>,
    pub source: Option<String>,
    pub path_prefix: Option<String>,
}

/// Row returned by [`query_scoped`].
#[derive(Debug, Clone, PartialEq)]
pub struct ScopedRow {
    pub path: String,
    pub chunk_index: i32,
    pub corpus: Option<String>,
    pub source: Option<String>,
    pub source_hash: Option<String>,
    pub excerpt: String,
    pub distance: f64,
}

/// Row returned by KNN (before JSON envelope in `main`).
#[derive(Debug, Clone, PartialEq)]
pub struct QueryHitRow {
    pub id: String,
    pub excerpt: String,
    pub chunk_index: i32,
    pub parent_id: Option<String>,
    pub distance: f64,
}

/// Persisted index manifest (single row, `id = 1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexManifest {
    pub schema_version: i32,
    pub embed_model: String,
    pub embed_weights_sha256: Option<String>,
    pub chunk_strategy: String,
    pub source_fingerprint: String,
    pub built_at_utc: String,
    /// `None` in an index built without `--namespace` or by a version before schema 2.
    pub namespace: Option<String>,
}

/// One line in the deterministic `source_fingerprint` (sorted at finalize).
pub fn fingerprint_line(path: &str, source_hash: Option<&str>, excerpt_hash: &str) -> String {
    format!("{path}\t{}\t{excerpt_hash}", source_hash.unwrap_or(""))
}

/// Finalize sorted fingerprint lines into a SHA-256 hex digest.
pub fn finalize_source_fingerprint(lines: &[String]) -> String {
    let mut sorted = lines.to_vec();
    sorted.sort();
    let body = sorted.join("\n");
    hex::encode(Sha256::digest(body.as_bytes()))
}

fn register_sqlite_vec() {
    // Load sqlite-vec before opening connections that need vec0. The `unsafe` here is
    // necessary, not incidental (issue #6): registering a SQLite extension callback is
    // inherently an FFI function-pointer cast, there is no safe alternative API. See
    // issue #6 for the HITL review that accepted this.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe {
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
}

/// Abre (ou cria) o DB e garante schema + extensão sqlite-vec.
pub fn open(path: &Path) -> Result<Connection, String> {
    let conn = open_for_index(path)?;
    init_schema(&conn)?;
    Ok(conn)
}

/// Opens or creates the DB without touching the schema. The index run calls [`init_schema`]
/// inside its transaction, so a refused run rolls the upgrade back and two runs never race it.
pub fn open_for_index(path: &Path) -> Result<Connection, String> {
    register_sqlite_vec();
    Connection::open(path).map_err(|e| format!("open db: {e}"))
}

/// Opens an index for `--query`: never creates the file nor changes the schema (ADR-0011).
///
/// Read-write without `CREATE`, not read-only: a read-only connection cannot roll back the
/// journal a killed index run leaves behind. SQLite falls back to read-only by itself when
/// the file is write-protected.
pub fn open_existing(path: &Path) -> Result<Connection, String> {
    register_sqlite_vec();
    let flags = OpenFlags::default().difference(OpenFlags::SQLITE_OPEN_CREATE);
    Connection::open_with_flags(path, flags).map_err(|e| {
        let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
        if !path.exists() && parent.is_none_or(Path::is_dir) {
            MISSING_MANIFEST.to_string()
        } else {
            format!("open db: {e}")
        }
    })
}

fn table_has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| format!("pragma table_info: {e}"))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| format!("pragma rows: {e}"))?;
    for name in rows.flatten() {
        if name == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn migrate_documents(conn: &Connection) -> Result<(), String> {
    if !table_has_column(conn, "documents", "excerpt")? {
        conn.execute(
            "ALTER TABLE documents ADD COLUMN excerpt TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|e| format!("migrate excerpt: {e}"))?;
    }
    if !table_has_column(conn, "documents", "chunk_index")? {
        conn.execute(
            "ALTER TABLE documents ADD COLUMN chunk_index INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| format!("migrate chunk_index: {e}"))?;
    }
    if !table_has_column(conn, "documents", "parent_id")? {
        conn.execute("ALTER TABLE documents ADD COLUMN parent_id TEXT", [])
            .map_err(|e| format!("migrate parent_id: {e}"))?;
    }
    for label in ["corpus", "source", "namespace"] {
        if !table_has_column(conn, "documents", label)? {
            conn.execute(
                &format!("ALTER TABLE documents ADD COLUMN {label} TEXT"),
                [],
            )
            .map_err(|e| format!("migrate {label}: {e}"))?;
        }
    }
    Ok(())
}

/// Creates the tables, or upgrades an older schema by adding columns.
pub fn init_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS documents (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            path TEXT NOT NULL UNIQUE,
            excerpt TEXT NOT NULL DEFAULT '',
            excerpt_hash TEXT NOT NULL,
            source_hash TEXT,
            chunk_index INTEGER NOT NULL DEFAULT 0,
            parent_id TEXT,
            updated_utc TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
        );
        "#,
    )
    .map_err(|e| format!("schema documents: {e}"))?;

    migrate_documents(conn)?;

    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS index_manifest (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            schema_version INTEGER NOT NULL,
            embed_model TEXT NOT NULL,
            embed_weights_sha256 TEXT,
            chunk_strategy TEXT NOT NULL,
            source_fingerprint TEXT NOT NULL,
            built_at_utc TEXT NOT NULL
        );
        "#,
    )
    .map_err(|e| format!("schema index_manifest: {e}"))?;
    if !table_has_column(conn, "index_manifest", "namespace")? {
        conn.execute("ALTER TABLE index_manifest ADD COLUMN namespace TEXT", [])
            .map_err(|e| format!("migrate namespace: {e}"))?;
    }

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

/// Upsert path + excerpt metadata + vector. All or nothing for this record: on failure the
/// savepoint undoes the partial write and the surrounding transaction, if any, goes on.
pub fn upsert(conn: &Connection, doc: &DocumentUpsert, embedding: &[f32]) -> Result<(), String> {
    if embedding.len() != EMBEDDING_DIM {
        return Err(format!(
            "embedding dim {} != expected {EMBEDDING_DIM}",
            embedding.len()
        ));
    }

    conn.execute_batch("SAVEPOINT lynx_upsert")
        .map_err(|e| format!("begin upsert: {e}"))?;
    let written = upsert_rows(conn, doc, embedding);
    let end = if written.is_ok() {
        "RELEASE lynx_upsert"
    } else {
        "ROLLBACK TO lynx_upsert; RELEASE lynx_upsert"
    };
    let ended = conn
        .execute_batch(end)
        .map_err(|e| format!("end upsert: {e}"));
    written.and(ended)
}

fn upsert_rows(conn: &Connection, doc: &DocumentUpsert, embedding: &[f32]) -> Result<(), String> {
    conn.execute(
        r#"
        INSERT INTO documents
            (path, excerpt, excerpt_hash, source_hash, chunk_index, parent_id, corpus, source,
             namespace)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
        ON CONFLICT(path) DO UPDATE SET
            excerpt = excluded.excerpt,
            excerpt_hash = excluded.excerpt_hash,
            source_hash = excluded.source_hash,
            chunk_index = excluded.chunk_index,
            parent_id = excluded.parent_id,
            corpus = excluded.corpus,
            source = excluded.source,
            namespace = excluded.namespace,
            updated_utc = strftime('%Y-%m-%dT%H:%M:%fZ','now')
        "#,
        params![
            doc.path,
            doc.excerpt,
            doc.excerpt_hash,
            doc.source_hash,
            doc.chunk_index,
            doc.parent_id,
            doc.corpus,
            doc.source,
            doc.namespace,
        ],
    )
    .map_err(|e| format!("upsert documents: {e}"))?;

    let document_id: i64 = conn
        .query_row(
            "SELECT id FROM documents WHERE path = ?1",
            params![doc.path],
            |row| row.get(0),
        )
        .map_err(|e| format!("lookup document id: {e}"))?;

    let blob = f32_slice_to_le_bytes(embedding);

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

pub fn load_manifest(conn: &Connection) -> Result<IndexManifest, String> {
    let has_table: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'index_manifest')",
            [],
            |row| row.get(0),
        )
        .map_err(|e| format!("read index_manifest: {e}"))?;
    if !has_table {
        return Err(MISSING_MANIFEST.to_string());
    }
    // A query never migrates (ADR-0011), so a schema 1 index still lacks the column here.
    let namespace = if table_has_column(conn, "index_manifest", "namespace")? {
        "namespace"
    } else {
        "NULL"
    };
    let manifest = conn
        .query_row(
            &format!(
                r#"
        SELECT schema_version, embed_model, embed_weights_sha256,
               chunk_strategy, source_fingerprint, built_at_utc, {namespace}
        FROM index_manifest WHERE id = 1
        "#
            ),
            [],
            |row| {
                Ok(IndexManifest {
                    schema_version: row.get(0)?,
                    embed_model: row.get(1)?,
                    embed_weights_sha256: row.get(2)?,
                    chunk_strategy: row.get(3)?,
                    source_fingerprint: row.get(4)?,
                    built_at_utc: row.get(5)?,
                    namespace: row.get(6)?,
                })
            },
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => MISSING_MANIFEST.to_string(),
            e => format!("read index_manifest: {e}"),
        })?;
    if manifest.schema_version > MANIFEST_SCHEMA_VERSION {
        return Err(format!(
            "index_schema_unsupported: index={} supported={MANIFEST_SCHEMA_VERSION} (use a newer latent-lynx)",
            manifest.schema_version
        ));
    }
    Ok(manifest)
}

/// Fail closed when query embedder does not match the index manifest (issue #22-D).
pub fn check_index_fresh(
    conn: &Connection,
    embed_model: &str,
    embed_weights_sha256: Option<&str>,
    allow_stale: bool,
) -> Result<(), String> {
    let manifest = load_manifest(conn)?;
    let stale = if manifest.embed_model != embed_model {
        Some(format!(
            "stale_index:embedder_mismatch: index={} query={}",
            manifest.embed_model, embed_model
        ))
    } else if let Some(expected) = manifest.embed_weights_sha256.as_deref() {
        if embed_weights_sha256 != Some(expected) {
            Some(format!(
                "stale_index:weights_sha256_mismatch: index={} query={}",
                expected,
                embed_weights_sha256.unwrap_or("(none)")
            ))
        } else {
            None
        }
    } else {
        None
    };

    match stale {
        Some(msg) if allow_stale => {
            eprintln!("lynx: WARN {msg}");
            Ok(())
        }
        Some(msg) => Err(msg),
        None => Ok(()),
    }
}

/// Check if index can be written to (guard against model mismatch).
/// Called in `run_index` BEFORE the first upsert.
/// Returns Ok(()) if the index can be written to, Err with specific message otherwise.
pub fn check_index_writable(
    conn: &Connection,
    embed_model: &str,
    embed_weights_sha256: Option<&str>,
) -> Result<(), String> {
    // Try to load the manifest
    let manifest = match load_manifest(conn) {
        Ok(m) => m,
        Err(e) if e != MISSING_MANIFEST => return Err(e),
        Err(_) => {
            // No manifest: check if there are any documents
            let count: i64 = conn
                .query_row("SELECT COUNT(*) FROM documents", [], |r| r.get(0))
                .map_err(|e| format!("count documents: {e}"))?;
            if count == 0 {
                // No manifest, no documents -> Ok (fresh DB)
                return Ok(());
            } else {
                // No manifest but has documents -> Err
                return Err(format!(
                    "index_model_unknown: db has {} vectors and no index manifest (use a new --db)",
                    count
                ));
            }
        }
    };

    // Case: different embed_model
    if manifest.embed_model != embed_model {
        return Err(format!(
            "index_model_mismatch:embedder: index={} run={} (use a new --db to change model)",
            manifest.embed_model, embed_model
        ));
    }

    // Case: same embed_model, check hash
    match manifest.embed_weights_sha256.as_deref() {
        Some(stored_hash) => {
            if embed_weights_sha256 != Some(stored_hash) {
                return Err(format!(
                    "index_model_mismatch:weights_sha256: index={} run={} (use a new --db to change model)",
                    stored_hash,
                    embed_weights_sha256.unwrap_or("(none)")
                ));
            }
            // Same model, same hash -> Ok
            Ok(())
        }
        None => {
            // Hash is NULL in manifest (v0.1.0 compat) -> Ok
            Ok(())
        }
    }
}

/// Refuse to write records of one namespace into an index of another (ADR-0013). Called after
/// [`check_index_writable`], so a missing manifest here means an empty index.
///
/// An index with a namespace also gets a trigger that aborts any insert without one. v0.1.0
/// does not read the schema version, and commits each record before the manifest: killed
/// halfway, it would leave records of another project under this namespace.
pub fn claim_namespace(conn: &Connection, run: Option<&str>) -> Result<(), String> {
    match load_manifest(conn) {
        Ok(m) if m.namespace.as_deref() == run => {}
        Ok(m) => return Err(namespace_mismatch(m.namespace.as_deref(), run)),
        Err(e) if e == MISSING_MANIFEST => {}
        Err(e) => return Err(e),
    }
    if run.is_some() {
        conn.execute_batch(
            "CREATE TRIGGER IF NOT EXISTS lynx_namespace_guard BEFORE INSERT ON documents
             WHEN NEW.namespace IS NULL
             BEGIN SELECT RAISE(ABORT, 'index_schema_unsupported: index has a namespace'); END;",
        )
        .map_err(|e| format!("namespace guard: {e}"))?;
    }
    Ok(())
}

/// The manifest of the index, only if it belongs to `run` (ADR-0013).
pub fn manifest_of_namespace(conn: &Connection, run: &str) -> Result<IndexManifest, String> {
    let manifest = load_manifest(conn)?;
    match manifest.namespace.as_deref() {
        Some(ns) if ns == run => Ok(manifest),
        Some(ns) => Err(namespace_mismatch(Some(ns), Some(run))),
        None => {
            Err("index_namespace_missing (reindex into a new --db with --namespace)".to_string())
        }
    }
}

fn namespace_mismatch(index: Option<&str>, run: Option<&str>) -> String {
    format!(
        "index_namespace_mismatch: index={} run={} (use one --db per namespace)",
        index.unwrap_or("(none)"),
        run.unwrap_or("(none)")
    )
}

/// Fingerprint lines of every document in the index, not only the ones of the last run.
/// With a namespace, each line is a JSON array: no value can forge another line, and an absent
/// value differs from an empty one. Without it, the line format of 1.0.0 stays.
pub fn fingerprint_lines(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare("SELECT path, source_hash, excerpt_hash, corpus, source, namespace FROM documents")
        .map_err(|e| format!("prepare fingerprint: {e}"))?;
    let lines = stmt
        .query_map([], |row| {
            let path: String = row.get(0)?;
            let source_hash: Option<String> = row.get(1)?;
            let excerpt_hash: String = row.get(2)?;
            let labels: (Option<String>, Option<String>) = (row.get(3)?, row.get(4)?);
            let namespace: Option<String> = row.get(5)?;
            Ok(match namespace {
                None => fingerprint_line(&path, source_hash.as_deref(), &excerpt_hash),
                Some(_) => serde_json::json!([path, source_hash, excerpt_hash, labels.0, labels.1])
                    .to_string(),
            })
        })
        .and_then(Iterator::collect)
        .map_err(|e| format!("read fingerprint: {e}"))?;
    Ok(lines)
}

/// Replace the singleton index manifest after a successful index run.
pub fn write_manifest(
    conn: &Connection,
    namespace: Option<&str>,
    embed_model: &str,
    embed_weights_sha256: Option<&str>,
    fingerprint_lines: &[String],
) -> Result<(), String> {
    let source_fingerprint = finalize_source_fingerprint(fingerprint_lines);
    conn.execute("DELETE FROM index_manifest WHERE id = 1", [])
        .map_err(|e| format!("clear manifest: {e}"))?;
    conn.execute(
        r#"
        INSERT INTO index_manifest (
            id, schema_version, embed_model, embed_weights_sha256,
            chunk_strategy, source_fingerprint, built_at_utc, namespace
        ) VALUES (
            1, ?1, ?2, ?3, ?4, ?5, strftime('%Y-%m-%dT%H:%M:%fZ','now'), ?6
        )
        "#,
        params![
            MANIFEST_SCHEMA_VERSION,
            embed_model,
            embed_weights_sha256,
            CHUNK_STRATEGY_WHOLE_EXCERPT_V1,
            source_fingerprint,
            namespace,
        ],
    )
    .map_err(|e| format!("write manifest: {e}"))?;
    Ok(())
}

/// KNN search: top-K by L2 distance (sqlite-vec vec0 `MATCH` + `k`).
pub fn query(
    conn: &Connection,
    embedding: &[f32],
    top_k: usize,
) -> Result<Vec<QueryHitRow>, String> {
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
    let sql = r#"
        SELECT d.path, d.excerpt, d.chunk_index, d.parent_id, knn.distance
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
            Ok(QueryHitRow {
                id: row.get(0)?,
                excerpt: row.get(1)?,
                chunk_index: row.get(2)?,
                parent_id: row.get(3)?,
                distance: row.get(4)?,
            })
        })
        .map_err(|e| format!("query knn: {e}"))?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| format!("read knn row: {e}"))?);
    }
    Ok(out)
}

/// Exact search over the rows that pass the filters, in a total order: distance, then `path` in
/// byte order, then `chunk_index` (ADR-0013). The `vec0` KNN cuts ties in an internal order, so
/// it cannot give a reproducible result here.
pub fn query_scoped(
    conn: &Connection,
    embedding: &[f32],
    top_k: usize,
    namespace: &str,
    filters: &Filters,
) -> Result<Vec<ScopedRow>, String> {
    if embedding.len() != EMBEDDING_DIM {
        return Err(format!(
            "embedding dim {} != expected {EMBEDDING_DIM}",
            embedding.len()
        ));
    }
    let mut stmt = conn
        .prepare(
            r#"
        SELECT d.path, d.chunk_index, d.corpus, d.source, d.source_hash, d.excerpt,
               vec_distance_l2(v.embedding, ?1) AS distance
        FROM vec_documents v CROSS JOIN documents d ON d.id = v.document_id
        WHERE d.namespace = ?6
          AND (?3 IS NULL OR d.corpus = ?3)
          AND (?4 IS NULL OR d.source = ?4)
          AND (?5 IS NULL OR substr(CAST(d.path AS BLOB), 1, length(?5)) = ?5)
        ORDER BY distance, d.path, d.chunk_index
        LIMIT ?2
        "#,
        )
        .map_err(|e| format!("prepare scoped query: {e}"))?;
    let rows = stmt
        .query_map(
            params![
                f32_slice_to_le_bytes(embedding),
                top_k as i64,
                filters.corpus,
                filters.source,
                filters.path_prefix.as_deref().map(str::as_bytes),
                namespace,
            ],
            |row| {
                Ok(ScopedRow {
                    path: row.get(0)?,
                    chunk_index: row.get(1)?,
                    corpus: row.get(2)?,
                    source: row.get(3)?,
                    source_hash: row.get(4)?,
                    excerpt: row.get(5)?,
                    // SQLite turns NaN into NULL, which fails here instead of ranking first.
                    distance: row.get(6)?,
                })
            },
        )
        .and_then(Iterator::collect::<Result<Vec<_>, _>>)
        .map_err(|e| format!("scoped query: {e}"))?;
    if rows.iter().any(|r| !r.distance.is_finite()) {
        return Err("scoped query: non-finite distance".to_string());
    }
    Ok(rows)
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

    fn upsert_simple(conn: &Connection, path: &str, excerpt: &str, hash: &str, embedding: &[f32]) {
        let doc = DocumentUpsert {
            path: path.to_string(),
            excerpt: excerpt.to_string(),
            excerpt_hash: hash.to_string(),
            source_hash: None,
            chunk_index: 0,
            parent_id: None,
            ..Default::default()
        };
        upsert(conn, &doc, embedding).expect("upsert");
    }

    #[test]
    fn upsert_roundtrip() {
        let tmp = NamedTempFile::new().unwrap();
        let conn = open(tmp.path()).expect("open");
        let emb = mock_vector("hello");
        upsert_simple(&conn, "a.txt", "hello body", "deadbeef", &emb);
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM documents", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        upsert_simple(&conn, "a.txt", "hello again", "cafebabe", &emb);
        let excerpt: String = conn
            .query_row(
                "SELECT excerpt FROM documents WHERE path='a.txt'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(excerpt, "hello again");
    }

    #[test]
    fn query_knn_returns_nearest_path() {
        let tmp = NamedTempFile::new().unwrap();
        let conn = open(tmp.path()).expect("open");

        let hello = mock_vector("hello lynx sample CPF 000.000.000-00\n");
        let embeddings = mock_vector("second file about embeddings\n");
        upsert_simple(
            &conn,
            "a.txt",
            "hello lynx sample CPF 000.000.000-00\n",
            "h1",
            &hello,
        );
        upsert_simple(
            &conn,
            "b.md",
            "second file about embeddings\n",
            "h2",
            &embeddings,
        );

        let query_vec = mock_vector("hello lynx sample");
        let hits = query(&conn, &query_vec, 2).expect("query");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].id, "a.txt");
        assert!(hits[0].distance <= hits[1].distance);
    }

    #[test]
    fn query_sample_jsonl_excerpt_matches_indexed_path() {
        use crate::embed::Embedder;
        use crate::embed::MockEmbedder;
        use crate::input::iter_jsonl;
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
            let doc = DocumentUpsert {
                path: rec.path.clone(),
                excerpt: rec.excerpt.clone(),
                excerpt_hash: hash,
                source_hash: rec.source_hash.clone(),
                chunk_index: 0,
                parent_id: None,
                ..Default::default()
            };
            upsert(&conn, &doc, &vector).expect("upsert");
        }

        let query_vec = embedder.embed("hello lynx sample").expect("embed query");
        let hits = query(&conn, &query_vec, 3).expect("query");
        assert!(!hits.is_empty());
        assert_eq!(hits[0].id, "a.txt");
        assert!(hits[0].excerpt.contains("hello lynx sample"));
    }

    #[test]
    fn stale_index_rejects_embedder_mismatch() {
        let tmp = NamedTempFile::new().unwrap();
        let conn = open(tmp.path()).expect("open");
        let emb = mock_vector("x");
        upsert_simple(&conn, "a.txt", "x", "h", &emb);
        write_manifest(
            &conn,
            None,
            "mock-sha256-384",
            None,
            &["a.txt\t\th".to_string()],
        )
        .expect("manifest");

        let err = check_index_fresh(&conn, "other-embedder", None, false).unwrap_err();
        assert!(
            err.starts_with("stale_index:embedder_mismatch"),
            "got {err}"
        );
    }

    #[test]
    fn allow_stale_accepts_model_and_weights_mismatch() {
        let tmp = NamedTempFile::new().unwrap();
        let conn = open(tmp.path()).expect("open");
        write_manifest(&conn, None, "model-a", Some("sha-a"), &[]).expect("manifest");

        let err = check_index_fresh(&conn, "model-a", Some("sha-b"), false).unwrap_err();
        assert_eq!(
            err,
            "stale_index:weights_sha256_mismatch: index=sha-a query=sha-b"
        );
        check_index_fresh(&conn, "model-a", Some("sha-b"), true).expect("other weights");
        check_index_fresh(&conn, "model-b", Some("sha-a"), true).expect("other model");
    }

    #[test]
    fn failed_upsert_leaves_no_partial_record() {
        let tmp = NamedTempFile::new().unwrap();
        let conn = open(tmp.path()).expect("open");
        conn.execute_batch("DROP TABLE vec_documents").unwrap();
        let doc = DocumentUpsert {
            path: "a.txt".into(),
            excerpt: "a".into(),
            excerpt_hash: "h".into(),
            source_hash: None,
            chunk_index: 0,
            parent_id: None,
            ..Default::default()
        };
        upsert(&conn, &doc, &mock_vector("a")).unwrap_err();
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM documents", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
        assert!(conn.is_autocommit(), "savepoint left open");
    }

    #[test]
    fn missing_manifest_errors_on_check() {
        let tmp = NamedTempFile::new().unwrap();
        let conn = open(tmp.path()).expect("open");
        let err = check_index_fresh(&conn, "mock-sha256-384", None, false).unwrap_err();
        assert_eq!(err, "missing_index_manifest");
    }

    #[test]
    fn finalize_source_fingerprint_is_order_independent() {
        let a = finalize_source_fingerprint(&["b\t\th2".to_string(), "a\t\th1".to_string()]);
        let b = finalize_source_fingerprint(&["a\t\th1".to_string(), "b\t\th2".to_string()]);
        assert_eq!(a, b);
    }
}
