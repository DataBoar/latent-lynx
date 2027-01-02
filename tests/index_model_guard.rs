//! Index model guard tests (D5.1-13 to D5.1-16).
//!
//! These tests run without weights and without the `candle` feature.
//! They verify the index guard logic: check_index_writable, check_index_fresh,
//! and binary CLI behavior.

use rusqlite::Connection;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_latent-lynx");

fn run_bin(args: &[&str], stdin: Option<&Path>) -> Output {
    let entrada = match stdin {
        Some(p) => Stdio::from(File::open(p).expect("abrir input")),
        None => Stdio::null(),
    };
    Command::new(BIN)
        .args(args)
        .stdin(entrada)
        .output()
        .expect("rodar binário")
}

fn texto(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn s(p: &Path) -> &str {
    p.to_str().expect("caminho UTF-8")
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn sample_jsonl() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/sample.jsonl")
}

/// D5.1-13 (store, sem pesos): check_index_writable covers the 5 rows of the guard table,
/// each with the exact message text. The <n> of index_model_unknown is the count of documents.
#[test]
fn d5_1_13_check_index_writable_five_cases() {
    use latent_lynx::embed::mock_vector;
    use latent_lynx::store::{check_index_writable, open, upsert, write_manifest, DocumentUpsert};
    use tempfile::NamedTempFile;

    let tmp = NamedTempFile::new().unwrap();
    let conn = open(tmp.path()).unwrap();

    // Case 1: no manifest, no documents -> Ok
    let res = check_index_writable(&conn, "model-a", Some("sha-a"));
    assert!(res.is_ok(), "case 1: expected Ok, got {:?}", res);

    // Case 2: same embed_model and same hash -> Ok (reindexação incremental)
    {
        let emb = mock_vector("doc1");
        let doc = DocumentUpsert {
            path: "doc1".into(),
            excerpt: "doc1".into(),
            excerpt_hash: sha256_hex(b"doc1"),
            source_hash: None,
            chunk_index: 0,
            parent_id: None,
            ..Default::default()
        };
        upsert(&conn, &doc, &emb).unwrap();
        write_manifest(
            &conn,
            None,
            "model-a",
            Some("sha-a"),
            &["doc1\t\tsha1".into()],
        )
        .unwrap();
    }
    let res = check_index_writable(&conn, "model-a", Some("sha-a"));
    assert!(res.is_ok(), "case 2: expected Ok, got {:?}", res);

    // Case 3: same embed_model, hash NULL in manifest -> Ok (v0.1.0 compat)
    {
        let conn2 = Connection::open(tmp.path()).unwrap();
        conn2
            .execute("UPDATE index_manifest SET embed_weights_sha256 = NULL", [])
            .unwrap();
    }
    let conn = open(tmp.path()).unwrap();
    let res = check_index_writable(&conn, "model-a", Some("sha-a"));
    assert!(res.is_ok(), "case 3: expected Ok, got {:?}", res);

    // Case 4: different embed_model -> Err with exact message
    let tmp = NamedTempFile::new().unwrap();
    let conn = open(tmp.path()).unwrap();
    let emb = mock_vector("doc1");
    let doc = DocumentUpsert {
        path: "doc1".into(),
        excerpt: "doc1".into(),
        excerpt_hash: sha256_hex(b"doc1"),
        source_hash: None,
        chunk_index: 0,
        parent_id: None,
        ..Default::default()
    };
    upsert(&conn, &doc, &emb).unwrap();
    write_manifest(
        &conn,
        None,
        "model-a",
        Some("sha-a"),
        &["doc1\t\tsha1".into()],
    )
    .unwrap();
    let res = check_index_writable(&conn, "model-b", Some("sha-b"));
    assert!(res.is_err(), "case 4: expected Err");
    let err = res.unwrap_err();
    assert_eq!(
        err,
        "index_model_mismatch:embedder: index=model-a run=model-b (use a new --db to change model)"
    );

    // Case 5: same embed_model, different hash -> Err with exact message
    let tmp = NamedTempFile::new().unwrap();
    let conn = open(tmp.path()).unwrap();
    let emb = mock_vector("doc1");
    let doc = DocumentUpsert {
        path: "doc1".into(),
        excerpt: "doc1".into(),
        excerpt_hash: sha256_hex(b"doc1"),
        source_hash: None,
        chunk_index: 0,
        parent_id: None,
        ..Default::default()
    };
    upsert(&conn, &doc, &emb).unwrap();
    write_manifest(
        &conn,
        None,
        "model-a",
        Some("sha-a"),
        &["doc1\t\tsha1".into()],
    )
    .unwrap();
    let res = check_index_writable(&conn, "model-a", Some("sha-b"));
    assert!(res.is_err(), "case 5: expected Err");
    let err = res.unwrap_err();
    assert_eq!(
        err,
        "index_model_mismatch:weights_sha256: index=sha-a run=sha-b (use a new --db to change model)"
    );

    // Case 6: no manifest but has documents -> Err with document count
    let tmp = NamedTempFile::new().unwrap();
    let conn = open(tmp.path()).unwrap();
    let emb = mock_vector("doc1");
    let doc = DocumentUpsert {
        path: "doc1".into(),
        excerpt: "doc1".into(),
        excerpt_hash: sha256_hex(b"doc1"),
        source_hash: None,
        chunk_index: 0,
        parent_id: None,
        ..Default::default()
    };
    upsert(&conn, &doc, &emb).unwrap();
    // No write_manifest called
    let res = check_index_writable(&conn, "model-a", Some("sha-a"));
    assert!(res.is_err(), "case 6: expected Err");
    let err = res.unwrap_err();
    assert_eq!(
        err,
        "index_model_unknown: db has 1 vectors and no index manifest (use a new --db)"
    );
}

/// D5.1-14 (store, sem pesos): check_index_fresh accepts manifest
/// ("candle-minilm-l6-v2", NULL) with query ("candle-minilm-l6-v2", Some(sha do L6))
/// and rejects ("candle-minilm-l6-v2", Some(A)) with query Some(B).
#[test]
fn d5_1_14_check_index_fresh_compat_and_reject() {
    use latent_lynx::embed::mock_vector;
    use latent_lynx::store::{check_index_fresh, open, upsert, write_manifest, DocumentUpsert};
    use tempfile::NamedTempFile;

    // Case 1: manifest with NULL hash, same model name -> accept (v0.1.0 compat)
    let tmp = NamedTempFile::new().unwrap();
    let conn = open(tmp.path()).unwrap();
    let emb = mock_vector("doc1");
    let doc = DocumentUpsert {
        path: "doc1".into(),
        excerpt: "doc1".into(),
        excerpt_hash: sha256_hex(b"doc1"),
        source_hash: None,
        chunk_index: 0,
        parent_id: None,
        ..Default::default()
    };
    upsert(&conn, &doc, &emb).unwrap();
    write_manifest(
        &conn,
        None,
        "candle-minilm-l6-v2",
        None,
        &["doc1\t\tsha1".into()],
    )
    .unwrap();
    let res = check_index_fresh(&conn, "candle-minilm-l6-v2", Some("sha-do-l6"), false);
    assert!(res.is_ok(), "case 1: expected Ok, got {:?}", res);

    // Case 2: manifest with hash A, query with hash B -> reject weights_sha256_mismatch
    let tmp = NamedTempFile::new().unwrap();
    let conn = open(tmp.path()).unwrap();
    let emb = mock_vector("doc1");
    let doc = DocumentUpsert {
        path: "doc1".into(),
        excerpt: "doc1".into(),
        excerpt_hash: sha256_hex(b"doc1"),
        source_hash: None,
        chunk_index: 0,
        parent_id: None,
        ..Default::default()
    };
    upsert(&conn, &doc, &emb).unwrap();
    write_manifest(
        &conn,
        None,
        "candle-minilm-l6-v2",
        Some("hash-A"),
        &["doc1\t\tsha1".into()],
    )
    .unwrap();
    let res = check_index_fresh(&conn, "candle-minilm-l6-v2", Some("hash-B"), false);
    assert!(res.is_err(), "case 2: expected Err");
    let err = res.unwrap_err();
    assert!(
        err.starts_with("stale_index:weights_sha256_mismatch"),
        "unexpected error: {}",
        err
    );
    assert!(err.contains("index=hash-A"));
    assert!(err.contains("query=hash-B"));

    // Existing tests should still pass (tested implicitly by other tests)
}

/// D5.1-15 (binário, sem pesos): DB with 1 doc and manifest
/// ("candle-minilm-l6-v2", Some(<sha do L6>)), run with --embedder mock,
/// exit 1, stdout empty, stderr with fatal message, DB unchanged.
#[test]
fn d5_1_15_binary_embedder_mismatch() {
    use latent_lynx::embed::mock_vector;
    use latent_lynx::store::{open, upsert, write_manifest, DocumentUpsert};
    use tempfile::NamedTempFile;

    let tmp = NamedTempFile::new().unwrap();
    let db_path = tmp.path().to_path_buf();
    let conn = open(&db_path).unwrap();

    // Prepare DB with L6 manifest (hash not NULL)
    let emb = mock_vector("doc1");
    let doc = DocumentUpsert {
        path: "doc1".into(),
        excerpt: "doc1".into(),
        excerpt_hash: sha256_hex(b"doc1"),
        source_hash: None,
        chunk_index: 0,
        parent_id: None,
        ..Default::default()
    };
    upsert(&conn, &doc, &emb).unwrap();
    write_manifest(
        &conn,
        None,
        "candle-minilm-l6-v2",
        Some("sha-do-l6"),
        &["doc1\t\tsha1".into()],
    )
    .unwrap();

    // Count documents and vectors before
    let docs_before: i64 = conn
        .query_row("SELECT COUNT(*) FROM documents", [], |r| r.get(0))
        .unwrap();
    let vecs_before: i64 = conn
        .query_row("SELECT COUNT(*) FROM vec_documents", [], |r| r.get(0))
        .unwrap();
    let manifest_before: String = conn
        .query_row("SELECT embed_model || '|' || COALESCE(embed_weights_sha256, 'NULL') FROM index_manifest", [], |r| r.get(0))
        .unwrap();

    // Run binary with mock embedder (different from L6)
    let out = run_bin(
        &["--db", s(&db_path), "--embedder", "mock"],
        Some(&sample_jsonl()),
    );

    // Verify exit code, stdout, stderr
    assert_eq!(
        out.status.code(),
        Some(1),
        "exit code should be 1, stderr: {}",
        texto(&out.stderr)
    );
    assert!(out.stdout.is_empty(), "stdout should be empty");
    let stderr = texto(&out.stderr);
    assert!(
        stderr.contains("lynx: fatal: index_model_mismatch:embedder: index=candle-minilm-l6-v2 run=mock-sha256-384"),
        "stderr missing expected message: {}",
        stderr
    );

    // Verify DB unchanged
    let conn2 = open(&db_path).unwrap();
    let docs_after: i64 = conn2
        .query_row("SELECT COUNT(*) FROM documents", [], |r| r.get(0))
        .unwrap();
    let vecs_after: i64 = conn2
        .query_row("SELECT COUNT(*) FROM vec_documents", [], |r| r.get(0))
        .unwrap();
    let manifest_after: String = conn2
        .query_row("SELECT embed_model || '|' || COALESCE(embed_weights_sha256, 'NULL') FROM index_manifest", [], |r| r.get(0))
        .unwrap();

    assert_eq!(docs_after, docs_before, "documents changed");
    assert_eq!(vecs_after, vecs_before, "vec_documents changed");
    assert_eq!(manifest_after, manifest_before, "manifest changed");
}

/// D5.1-16 (binário, sem pesos): DB with 2 docs and no manifest,
/// index with --embedder mock -> exit 1, index_model_unknown.
/// DB indexed with mock, re-index with mock -> exit 0.
#[test]
fn d5_1_16_binary_no_manifest_and_reindex() {
    use latent_lynx::embed::mock_vector;
    use latent_lynx::store::{open, upsert, DocumentUpsert};
    use tempfile::NamedTempFile;

    // Case 1: DB with 2 docs, no manifest
    let tmp = NamedTempFile::new().unwrap();
    let db_path = tmp.path().to_path_buf();
    let conn = open(&db_path).unwrap();

    let emb = mock_vector("doc1");
    let doc1 = DocumentUpsert {
        path: "doc1".into(),
        excerpt: "doc1".into(),
        excerpt_hash: sha256_hex(b"doc1"),
        source_hash: None,
        chunk_index: 0,
        parent_id: None,
        ..Default::default()
    };
    upsert(&conn, &doc1, &emb).unwrap();

    let doc2 = DocumentUpsert {
        path: "doc2".into(),
        excerpt: "doc2".into(),
        excerpt_hash: sha256_hex(b"doc2"),
        source_hash: None,
        chunk_index: 0,
        parent_id: None,
        ..Default::default()
    };
    upsert(&conn, &doc2, &emb).unwrap();

    // No write_manifest

    // Run binary with mock embedder
    let out = run_bin(
        &["--db", s(&db_path), "--embedder", "mock"],
        Some(&sample_jsonl()),
    );

    assert_eq!(out.status.code(), Some(1), "stderr: {}", texto(&out.stderr));
    assert!(out.stdout.is_empty());
    let stderr = texto(&out.stderr);
    assert!(
        stderr.contains("lynx: fatal: index_model_unknown: db has 2 vectors and no index manifest (use a new --db)"),
        "unexpected stderr: {}",
        stderr
    );

    // Case 2: DB indexed with mock, re-index with mock -> exit 0
    let tmp = NamedTempFile::new().unwrap();
    let db_path2 = tmp.path().to_path_buf();

    // First index with mock
    let out1 = run_bin(
        &["--db", s(&db_path2), "--embedder", "mock"],
        Some(&sample_jsonl()),
    );
    assert_eq!(
        out1.status.code(),
        Some(0),
        "first index failed: {}",
        texto(&out1.stderr)
    );

    // Second index with mock (reindexação do mesmo modelo)
    let out2 = run_bin(
        &["--db", s(&db_path2), "--embedder", "mock"],
        Some(&sample_jsonl()),
    );
    assert_eq!(
        out2.status.code(),
        Some(0),
        "reindex failed: {}",
        texto(&out2.stderr)
    );
}
