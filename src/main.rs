//! Latent Lynx — source-agnostic JSONL → embeddings → sqlite-vec.
//!
//! DOUTRINA: Rust only · candle (não rust-bert) · sqlite-vec local · fail-graceful · sem LLM.

use clap::Parser;
use latent_lynx::context::{self, CONTEXT_CONTRACT_VERSION};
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
/// The `vec0` KNN limit, kept by contract 2.0.0.
const MAX_TOP_K: usize = 4096;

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

    /// Output contract of `--query`: `1.0.0` (default, `lynx_query_hits`) or `2.0.0`
    /// (`lynx_context_hits`: scoped, with provenance and budget; needs `--namespace`).
    #[arg(long)]
    contract: Option<String>,

    /// Namespace of the index, one per `--db`. Stored when indexing, required by contract 2.0.0.
    #[arg(long)]
    namespace: Option<String>,

    /// Contract 2.0.0: only records with this exact `corpus` label.
    #[arg(long)]
    corpus: Option<String>,

    /// Contract 2.0.0: only records with this exact `source` label.
    #[arg(long)]
    source: Option<String>,

    /// Contract 2.0.0: only records whose `path` starts with this text (no wildcards).
    #[arg(long)]
    path_prefix: Option<String>,

    /// Contract 2.0.0: hard limit for the sum of the returned excerpts, in `--budget-unit`.
    #[arg(long)]
    budget: Option<u64>,

    /// Unit of `--budget`: `utf8-bytes`, or `tokens` with a `--count-profile`.
    #[arg(long)]
    budget_unit: Option<String>,

    /// Pinned token counting profile for `--budget-unit tokens` (none registered yet).
    #[arg(long)]
    count_profile: Option<String>,
}

/// Arguments of a contract 2.0.0 query, already checked.
struct ContextArgs {
    namespace: String,
    filters: store::Filters,
    limit: Option<u64>,
}

/// Checks the flags of ADR-0013 before any file is opened. `Some` only for a 2.0.0 query.
/// A flag that the chosen mode would ignore is refused, so a scope is never dropped in silence.
fn context_args(cli: &Cli) -> Result<Option<ContextArgs>, String> {
    let bad = |detail: &str| Err(format!("contract_args: {detail}"));
    let v2 = match cli.contract.as_deref() {
        None | Some(QUERY_CONTRACT_VERSION) => false,
        Some(CONTEXT_CONTRACT_VERSION) => true,
        Some(other) => {
            return Err(format!(
                "contract_unsupported: {other} (use 1.0.0 or 2.0.0)"
            ))
        }
    };
    let querying = cli.query.is_some();
    if cli.contract.is_some() && !querying {
        return bad("--contract needs --query");
    }
    for (flag, value) in [
        ("--namespace", &cli.namespace),
        ("--corpus", &cli.corpus),
        ("--source", &cli.source),
    ] {
        if value.as_deref().is_some_and(|v| !input::valid_label(v)) {
            return bad(&format!(
                "{flag} must have 1 to {} bytes and no control characters",
                input::MAX_LABEL_BYTES
            ));
        }
    }
    if !v2 {
        let only_v2 = cli.corpus.is_some()
            || cli.source.is_some()
            || cli.path_prefix.is_some()
            || cli.budget.is_some()
            || cli.budget_unit.is_some()
            || cli.count_profile.is_some();
        if only_v2 || (querying && cli.namespace.is_some()) {
            return bad("namespace, filters and budget in a query need --contract 2.0.0");
        }
        return Ok(None);
    }

    let Some(namespace) = cli.namespace.clone() else {
        return bad("--contract 2.0.0 needs --namespace");
    };
    if cli.allow_stale_index {
        return bad("--allow-stale-index is not accepted by --contract 2.0.0");
    }
    if cli.top_k > MAX_TOP_K {
        return bad(&format!("--top-k must be at most {MAX_TOP_K}"));
    }
    if let Some(prefix) = &cli.path_prefix {
        if prefix.is_empty() || prefix.chars().any(char::is_control) {
            return bad("--path-prefix must be non-empty and have no control characters");
        }
    }
    match (cli.budget, cli.budget_unit.as_deref(), &cli.count_profile) {
        (None, None, None) => {}
        (Some(0), _, _) => return bad("--budget must be greater than zero"),
        (Some(_), Some("utf8-bytes"), None) => {}
        (Some(_), Some("tokens"), Some(id)) => return Err(format!("count_profile_unknown: {id}")),
        (Some(_), Some("tokens"), None) => {
            return bad("--budget-unit tokens needs --count-profile")
        }
        _ => return bad("--budget needs --budget-unit utf8-bytes, or tokens with --count-profile"),
    }
    Ok(Some(ContextArgs {
        namespace,
        filters: store::Filters {
            corpus: cli.corpus.clone(),
            source: cli.source.clone(),
            path_prefix: cli.path_prefix.clone(),
        },
        limit: cli.budget,
    }))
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

    let context = context_args(cli)?;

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
    // One read snapshot: the manifest in the answer describes the same index as the hits.
    let conn = conn
        .unchecked_transaction()
        .map_err(|e| format!("begin query: {e}"))?;
    store::check_index_fresh(
        &conn,
        embedder.name(),
        embedder.weights_sha256(),
        cli.allow_stale_index,
    )?;
    let response = match context {
        None => to_json(&answer_query(&conn, embedder.as_ref(), text, cli.top_k)?)?,
        Some(args) => {
            let manifest = store::manifest_of_namespace(&conn, &args.namespace)?;
            let vector = embedder.embed_query(text)?;
            let rows =
                store::query_scoped(&conn, &vector, cli.top_k, &args.namespace, &args.filters)?;
            to_json(&context::build(
                manifest,
                args.filters,
                cli.top_k,
                args.limit,
                rows,
            ))?
        }
    };
    // Release the read lock first: a reader that stalls on the pipe must not block an index run.
    conn.finish().map_err(|e| format!("end query: {e}"))?;
    io::stdout()
        .lock()
        .write_all(&response)
        .map_err(|e| format!("write query json: {e}"))
}

fn to_json(response: &impl Serialize) -> Result<Vec<u8>, String> {
    let mut json = serde_json::to_vec(response).map_err(|e| format!("write query json: {e}"))?;
    json.push(b'\n');
    Ok(json)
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
    context_args(cli)?;
    let namespace = cli.namespace.as_deref();
    let embedder: Box<dyn Embedder> = make_embedder(&cli.embedder, cli.model_dir.as_deref())?;

    eprintln!("lynx: embedder={} db={}", embedder.name(), cli.db.display());

    let mut conn = store::open_for_index(&cli.db)?;
    // One transaction per run (ADR-0011): an interrupted run leaves the previous index as it
    // was. Without the spill, a large run does not lock out a concurrent `--query`.
    conn.pragma_update(None, "cache_spill", false)
        .map_err(|e| format!("cache_spill: {e}"))?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| format!("begin index: {e}"))?;

    store::init_schema(&tx)?;
    // Guard: check if index can be written to (before first upsert)
    store::check_index_writable(&tx, embedder.name(), embedder.weights_sha256())?;
    store::claim_namespace(&tx, namespace)?;

    let stderr = io::stderr();
    let mut accepted = 0usize;
    let mut embedded_ok = 0usize;

    let reader: Box<dyn BufRead> = match &cli.input {
        Some(path) => Box::new(BufReader::new(
            File::open(path).map_err(|e| format!("open input {}: {e}", path.display()))?,
        )),
        None => Box::new(io::stdin().lock()),
    };
    let mut records = iter_jsonl_limited(reader, stderr.lock(), cli.max_record_bytes)
        .with_labels(namespace.is_some());
    for rec in records.by_ref() {
        accepted += 1;
        match process_one(&tx, embedder.as_ref(), &rec, namespace) {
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
            namespace,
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
    namespace: Option<&str>,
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
        corpus: rec.corpus.clone(),
        source: rec.source.clone(),
        namespace: namespace.map(str::to_string),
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
                ..Default::default()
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
