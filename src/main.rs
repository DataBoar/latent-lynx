//! Latent Lynx — source-agnostic JSONL → embeddings → sqlite-vec.
//!
//! DOUTRINA: Rust only · candle (não rust-bert) · sqlite-vec local · fail-graceful · sem LLM.

use clap::Parser;
use latent_lynx::embed::{make_embedder, Embedder};
use latent_lynx::input::{self, iter_jsonl_limited};
use latent_lynx::store;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Debug, Parser)]
#[command(
    name = "latent-lynx",
    about = "Local air-gapped embeddings from JSONL (excerpt + id/path) into sqlite-vec"
)]
struct Cli {
    /// Input `.jsonl` (omit = stdin). Ignored when `--query` is set.
    #[arg(short, long)]
    input: Option<PathBuf>,

    /// sqlite-vec database path.
    #[arg(short, long, default_value = "lynx.db")]
    db: PathBuf,

    /// Embedder: `mock` (default, deterministic) or `candle` (requires `--features candle` + `--model-dir`).
    #[arg(long, default_value = "mock")]
    embedder: String,

    /// Local directory with MiniLM safetensors (air-gap; never downloaded at runtime).
    #[arg(long)]
    model_dir: Option<PathBuf>,

    /// Query text for KNN search (skips indexing; prints JSON hits on stdout).
    #[arg(long)]
    query: Option<String>,

    /// Top-K neighbors when `--query` is set.
    #[arg(long, default_value_t = 5)]
    top_k: usize,

    /// Max bytes per JSONL record (CWE-400). Default 8 MiB.
    #[arg(long, default_value_t = input::MAX_RECORD_BYTES)]
    max_record_bytes: usize,
}

#[derive(Debug, Serialize)]
struct QueryHit {
    path: String,
    distance: f64,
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

    let conn = store::open(&cli.db)?;
    let vector = embedder.embed(text)?;
    let hits = store::query(&conn, &vector, cli.top_k)?;

    let json_hits: Vec<QueryHit> = hits
        .into_iter()
        .map(|(path, distance)| QueryHit { path, distance })
        .collect();

    let stdout = io::stdout();
    serde_json::to_writer(stdout.lock(), &json_hits)
        .map_err(|e| format!("write query json: {e}"))?;
    stdout
        .lock()
        .write_all(b"\n")
        .map_err(|e| format!("write newline: {e}"))?;
    Ok(())
}

fn run_index(cli: &Cli) -> Result<(usize, usize), String> {
    let embedder: Box<dyn Embedder> = make_embedder(&cli.embedder, cli.model_dir.as_deref())?;

    eprintln!("lynx: embedder={} db={}", embedder.name(), cli.db.display());

    let conn = store::open(&cli.db)?;

    let stderr = io::stderr();
    let mut accepted = 0usize;
    let mut embedded_ok = 0usize;

    match &cli.input {
        Some(path) => {
            let f = File::open(path).map_err(|e| format!("open input {}: {e}", path.display()))?;
            let reader = BufReader::new(f);
            for rec in iter_jsonl_limited(reader, stderr.lock(), cli.max_record_bytes) {
                accepted += 1;
                match process_one(&conn, embedder.as_ref(), &rec) {
                    Ok(()) => embedded_ok += 1,
                    Err(e) => eprintln!("lynx: skip embed/store for {}: {e}", rec.path),
                }
            }
        }
        None => {
            let stdin = io::stdin();
            let reader = BufReader::new(stdin.lock());
            for rec in iter_jsonl_limited(reader, stderr.lock(), cli.max_record_bytes) {
                accepted += 1;
                match process_one(&conn, embedder.as_ref(), &rec) {
                    Ok(()) => embedded_ok += 1,
                    Err(e) => eprintln!("lynx: skip embed/store for {}: {e}", rec.path),
                }
            }
        }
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
    store::upsert(conn, &rec.path, &hash, rec.source_hash.as_deref(), &vector)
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
