//! Latent Lynx — source-agnostic JSONL → embeddings → sqlite-vec.
//!
//! DOUTRINA: Rust only · candle (não rust-bert) · sqlite-vec local · fail-graceful · sem LLM.

use clap::Parser;
use latent_lynx::embed::{make_embedder, Embedder};
use latent_lynx::input::{self, iter_jsonl_limited};
use latent_lynx::store;
use rusqlite::TransactionBehavior;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use store::{DocumentUpsert, QueryHitRow};

pub const QUERY_CONTRACT_VERSION: &str = "1.0.0";
pub const QUERY_KIND: &str = "lynx_query_hits";

#[derive(Debug, Parser)]
#[command(
    name = "latent-lynx",
    version,
    about = "Local air-gapped embeddings from JSONL (excerpt + id/path) into sqlite-vec"
)]
struct Cli {
    /// Input `.jsonl` (omit = stdin). Ignored when `--query` is set.
    #[arg(short, long)]
    input: Option<PathBuf>,

    /// sqlite-vec database path.
    #[arg(short, long, default_value = "lynx.db")]
    db: PathBuf,

    /// Embedder: `candle` (default; real MiniLM, needs a build with `--features candle` and `--model-dir`) or `mock` (test tool: deterministic, not semantic).
    #[arg(long, default_value = "candle")]
    embedder: String,

    /// Local directory with MiniLM safetensors (air-gap; never downloaded at runtime).
    #[arg(long)]
    model_dir: Option<PathBuf>,

    /// Query text for KNN search (skips indexing). Stdout is one JSON object:
    /// `{"contract_version":"1.0.0","kind":"lynx_query_hits","hits":[...]}`.
    #[arg(long)]
    query: Option<String>,

    /// Top-K neighbors when `--query` is set.
    #[arg(long, default_value_t = 5)]
    top_k: usize,

    /// Max bytes per JSONL record (CWE-400). Default 8 MiB.
    #[arg(long, default_value_t = input::MAX_RECORD_BYTES)]
    max_record_bytes: usize,

    /// Allow query when embedder disagrees with index manifest (stderr WARN only).
    #[arg(long)]
    allow_stale_index: bool,
}

#[derive(Debug, Serialize)]
struct QueryLocator {
    path: String,
    chunk_index: i32,
}

#[derive(Debug, Serialize)]
struct QueryHitOut {
    id: String,
    excerpt: String,
    locator: QueryLocator,
    score: f64,
    distance: f64,
    chunk_index: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    parent_id: Option<String>,
}

#[derive(Debug, Serialize)]
struct QueryResponse {
    contract_version: &'static str,
    kind: &'static str,
    hits: Vec<QueryHitOut>,
}

pub fn distance_to_score(distance: f64) -> f64 {
    1.0 / (1.0 + distance)
}

fn row_to_hit(row: QueryHitRow) -> QueryHitOut {
    QueryHitOut {
        id: row.id.clone(),
        excerpt: row.excerpt,
        locator: QueryLocator {
            path: row.id.clone(),
            chunk_index: row.chunk_index,
        },
        score: distance_to_score(row.distance),
        distance: row.distance,
        chunk_index: row.chunk_index,
        parent_id: row.parent_id,
    }
}

fn build_query_response(rows: Vec<QueryHitRow>) -> QueryResponse {
    QueryResponse {
        contract_version: QUERY_CONTRACT_VERSION,
        kind: QUERY_KIND,
        hits: rows.into_iter().map(row_to_hit).collect(),
    }
}

fn excerpt_hash(excerpt: &str) -> String {
    let digest = Sha256::digest(excerpt.as_bytes());
    hex::encode(digest)
}

fn run_query(cli: &Cli) -> Result<(), String> {
    let text = cli
        .query
        .as_ref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "--query must be non-empty".to_string())?;

    if cli.input.is_some() {
        eprintln!("lynx: --input ignored in query mode");
    }

    let embedder: Box<dyn Embedder> = make_embedder(&cli.embedder, cli.model_dir.as_deref())?;
    eprintln!(
        "lynx: query mode embedder={} db={} top_k={}",
        embedder.name(),
        cli.db.display(),
        cli.top_k
    );

    let conn = store::open_existing(&cli.db)?;
    store::check_index_fresh(
        &conn,
        embedder.name(),
        embedder.weights_sha256(),
        cli.allow_stale_index,
    )?;
    let response = answer_query(&conn, embedder.as_ref(), text, cli.top_k)?;

    let stdout = io::stdout();
    serde_json::to_writer(stdout.lock(), &response)
        .map_err(|e| format!("write query json: {e}"))?;
    stdout
        .lock()
        .write_all(b"\n")
        .map_err(|e| format!("write newline: {e}"))?;
    Ok(())
}

fn answer_query(
    conn: &rusqlite::Connection,
    embedder: &dyn Embedder,
    text: &str,
    top_k: usize,
) -> Result<QueryResponse, String> {
    let vector = embedder.embed_query(text)?;
    Ok(build_query_response(store::query(conn, &vector, top_k)?))
}

fn run_index(cli: &Cli) -> Result<(usize, usize), String> {
    let embedder: Box<dyn Embedder> = make_embedder(&cli.embedder, cli.model_dir.as_deref())?;

    eprintln!("lynx: embedder={} db={}", embedder.name(), cli.db.display());

    let mut conn = store::open(&cli.db)?;
    // One transaction per run (ADR-0011): an interrupted run leaves the previous index as it
    // was. Without the spill, a large run does not lock out a concurrent `--query`.
    conn.pragma_update(None, "cache_spill", false)
        .map_err(|e| format!("cache_spill: {e}"))?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("begin index: {e}"))?;

    // Guard: check if index can be written to (before first upsert)
    store::check_index_writable(&tx, embedder.name(), embedder.weights_sha256())?;

    let stderr = io::stderr();
    let mut accepted = 0usize;
    let mut embedded_ok = 0usize;

    let reader: Box<dyn BufRead> = match &cli.input {
        Some(path) => Box::new(BufReader::new(
            File::open(path).map_err(|e| format!("open input {}: {e}", path.display()))?,
        )),
        None => Box::new(io::stdin().lock()),
    };
    let mut records = iter_jsonl_limited(reader, stderr.lock(), cli.max_record_bytes);
    for rec in records.by_ref() {
        accepted += 1;
        match process_one(&tx, embedder.as_ref(), &rec) {
            Ok(()) => embedded_ok += 1,
            Err(e) => {
                eprintln!("lynx: skip embed/store for {}: {e}", rec.path);
                // Some SQLite errors (disk full, I/O) roll the whole transaction back.
                if tx.is_autocommit() {
                    return Err(format!("index aborted: {e}"));
                }
            }
        }
    }
    if let Some(e) = records.io_error() {
        return Err(format!("read input: {e}"));
    }

    if embedded_ok > 0 {
        store::write_manifest(
            &tx,
            embedder.name(),
            embedder.weights_sha256(),
            &store::fingerprint_lines(&tx)?,
        )?;
        tx.commit().map_err(|e| format!("commit index: {e}"))?;
    }

    eprintln!("lynx: done accepted={accepted} stored={embedded_ok}");
    Ok((accepted, embedded_ok))
}

fn process_one(
    conn: &rusqlite::Connection,
    embedder: &dyn Embedder,
    rec: &input::AcceptedRecord,
) -> Result<(), String> {
    let vector = embedder.embed(&rec.excerpt)?;
    let hash = excerpt_hash(&rec.excerpt);
    let doc = DocumentUpsert {
        path: rec.path.clone(),
        excerpt: rec.excerpt.clone(),
        excerpt_hash: hash,
        source_hash: rec.source_hash.clone(),
        chunk_index: 0,
        parent_id: None,
    };
    store::upsert(conn, &doc, &vector)?;
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if cli.query.is_some() {
        match run_query(&cli) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("lynx: fatal: {e}");
                ExitCode::FAILURE
            }
        }
    } else {
        match run_index(&cli) {
            Ok((accepted, stored)) => {
                if accepted == 0 {
                    eprintln!("lynx: no accepted records (need excerpt + id/path; Quati adapter also needs excerptStatus=EXCERPT_OK)");
                    ExitCode::from(2)
                } else if stored == 0 {
                    ExitCode::from(3)
                } else {
                    ExitCode::SUCCESS
                }
            }
            Err(e) => {
                eprintln!("lynx: fatal: {e}");
                ExitCode::FAILURE
            }
        }
    }
}

#[cfg(test)]
mod query_output_tests {
    use super::*;
    use crate::store::QueryHitRow;

    #[test]
    fn query_response_has_contract_fields() {
        let json = serde_json::to_value(build_query_response(vec![QueryHitRow {
            id: "a.txt".into(),
            excerpt: "hello".into(),
            chunk_index: 0,
            parent_id: None,
            distance: 0.25,
        }]))
        .expect("json");
        assert_eq!(json["contract_version"], QUERY_CONTRACT_VERSION);
        assert_eq!(json["kind"], QUERY_KIND);
        let hit = &json["hits"][0];
        assert_eq!(hit["id"], "a.txt");
        assert_eq!(hit["excerpt"], "hello");
        assert_eq!(hit["chunk_index"], 0);
        assert!(hit.get("parent_id").is_none() || hit["parent_id"].is_null());
        assert_eq!(hit["distance"], 0.25);
        assert_eq!(hit["score"], distance_to_score(0.25));
        assert_eq!(hit["locator"]["path"], "a.txt");
    }
}

#[cfg(test)]
mod query_role_tests {
    use super::*;
    use latent_lynx::embed::{mock_vector, prefixed};

    /// Fake embedder with one prefix per role, like e5. `MockEmbedder` returns the same
    /// vector for both roles, so it cannot tell `embed` from `embed_query`.
    struct RoleEmbedder;

    impl Embedder for RoleEmbedder {
        fn name(&self) -> &'static str {
            "role-test"
        }
        fn embed(&self, text: &str) -> Result<Vec<f32>, String> {
            Ok(mock_vector(&prefixed("passage: ", text)))
        }
        fn embed_query(&self, text: &str) -> Result<Vec<f32>, String> {
            Ok(mock_vector(&prefixed("query: ", text)))
        }
    }

    #[test]
    fn query_mode_embeds_text_with_the_query_role() {
        let dir = tempfile::tempdir().expect("tempdir");
        let conn = store::open(&dir.path().join("lynx.db")).expect("open");
        for (path, stored_as) in [("as-query", "query: x"), ("as-passage", "passage: x")] {
            let doc = DocumentUpsert {
                path: path.into(),
                excerpt: "x".into(),
                excerpt_hash: excerpt_hash("x"),
                source_hash: None,
                chunk_index: 0,
                parent_id: None,
            };
            store::upsert(&conn, &doc, &mock_vector(stored_as)).expect("upsert");
        }
        let response = answer_query(&conn, &RoleEmbedder, "x", 1).expect("query");
        assert_eq!(response.hits[0].id, "as-query");
        assert_eq!(response.hits[0].distance, 0.0);
    }
}

#[cfg(test)]
mod cli_embedder_tests {
    use super::Cli;
    use clap::Parser;

    #[test]
    fn default_embedder_is_candle() {
        // D1.4-1: dado Cli::try_parse_from(["latent-lynx"]), quando leio o campo, então embedder == "candle"
        let cli = Cli::try_parse_from(["latent-lynx"]).expect("parse");
        assert_eq!(cli.embedder, "candle");
    }

    #[test]
    fn explicit_mock_embedder_is_accepted() {
        // D1.4-2: dado Cli::try_parse_from(["latent-lynx", "--embedder", "mock"]), então embedder == "mock"
        let cli = Cli::try_parse_from(["latent-lynx", "--embedder", "mock"]).expect("parse");
        assert_eq!(cli.embedder, "mock");
    }
}
