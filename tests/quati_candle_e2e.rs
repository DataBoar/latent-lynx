//! End-to-end: Quati JSONL → candle MiniLM → sqlite-vec → KNN (latent-lynx#24 dispatch a).
//!
//! Requires `--features candle` and `LYNX_MODEL_DIR` (local weights).

use latent_lynx::embed::make_embedder;
use latent_lynx::input::{iter_jsonl_limited, MAX_RECORD_BYTES};
use latent_lynx::store;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{sink, BufReader};
use std::path::PathBuf;
use tempfile::NamedTempFile;

#[derive(Debug, Deserialize)]
struct E2eExpected {
    query_text: String,
    expected_nearest_path: String,
    top_k: usize,
    tolerance: Tolerance,
}

#[derive(Debug, Deserialize)]
struct Tolerance {
    nearest_must_be_first: bool,
    strict_distance_order_when_top_k_at_least_2: bool,
}

fn excerpt_hash(excerpt: &str) -> String {
    hex::encode(Sha256::digest(excerpt.as_bytes()))
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn quati_jsonl_candle_index_and_knn_retrieval() {
    let model_dir = match std::env::var("LYNX_MODEL_DIR") {
        Ok(v) if !v.is_empty() => PathBuf::from(v),
        _ => {
            eprintln!("skip quati_candle_e2e: set LYNX_MODEL_DIR to local all-MiniLM-L6-v2");
            return;
        }
    };

    let expected_path = manifest_dir().join("tests/fixtures/quati_candle_e2e/expected.json");
    let expected_json = std::fs::read_to_string(&expected_path)
        .unwrap_or_else(|e| panic!("read expected.json: {e}"));
    let expected: E2eExpected =
        serde_json::from_str(&expected_json).unwrap_or_else(|e| panic!("parse expected: {e}"));

    let jsonl_path = manifest_dir().join("fixtures/sample.jsonl");
    assert!(
        jsonl_path.is_file(),
        "missing fixture {}",
        jsonl_path.display()
    );

    let embedder =
        make_embedder("candle", Some(&model_dir)).unwrap_or_else(|e| panic!("make_embedder: {e}"));
    assert_eq!(embedder.name(), "candle-minilm-l6-v2");

    let tmp = NamedTempFile::new().expect("tempdb");
    let conn = store::open(tmp.path()).expect("open db");

    let f = File::open(&jsonl_path).unwrap_or_else(|e| panic!("open sample.jsonl: {e}"));
    let reader = BufReader::new(f);
    let mut stored = 0usize;
    for rec in iter_jsonl_limited(reader, sink(), MAX_RECORD_BYTES) {
        let vector = embedder
            .embed(&rec.excerpt)
            .unwrap_or_else(|e| panic!("embed {}: {e}", rec.path));
        let hash = excerpt_hash(&rec.excerpt);
        let doc = store::DocumentUpsert {
            path: rec.path.clone(),
            excerpt: rec.excerpt.clone(),
            excerpt_hash: hash,
            source_hash: rec.source_hash.clone(),
            chunk_index: 0,
            parent_id: None,
            ..Default::default()
        };
        store::upsert(&conn, &doc, &vector).unwrap_or_else(|e| panic!("upsert {}: {e}", rec.path));
        stored += 1;
    }
    assert!(
        stored >= 2,
        "expected at least a.txt and b.md from sample.jsonl, got {stored}"
    );

    let query_vec = embedder
        .embed(&expected.query_text)
        .unwrap_or_else(|e| panic!("embed query: {e}"));
    let hits =
        store::query(&conn, &query_vec, expected.top_k).unwrap_or_else(|e| panic!("query: {e}"));

    assert!(!hits.is_empty(), "KNN returned no hits");
    if expected.tolerance.nearest_must_be_first {
        assert_eq!(
            hits[0].id, expected.expected_nearest_path,
            "nearest path mismatch; hits={hits:?}"
        );
    }

    if expected
        .tolerance
        .strict_distance_order_when_top_k_at_least_2
        && hits.len() >= 2
    {
        assert!(
            hits[0].distance < hits[1].distance,
            "expected strictly increasing L2 distance; hits={hits:?}"
        );
    }
}
