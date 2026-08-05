//! Latent Lynx — JSONL (Quati `excerpt`) → embeddings → sqlite-vec.
//!
//! DOUTRINA: Rust only · candle (não rust-bert) · sqlite-vec local · fail-graceful · sem LLM.

mod embed;
mod quati;
mod store;

use clap::Parser;
use embed::{make_embedder, Embedder};
use quati::iter_jsonl;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, BufReader};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Debug, Parser)]
#[command(
    name = "latent-lynx",
    about = "Local air-gapped embeddings from Quati JSONL (excerpt) into sqlite-vec"
)]
struct Cli {
    /// Input `.jsonl` (omit = stdin).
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
}

fn excerpt_hash(excerpt: &str) -> String {
    let digest = Sha256::digest(excerpt.as_bytes());
    hex::encode(digest)
}

fn run() -> Result<(usize, usize), String> {
    let cli = Cli::parse();
    let embedder: Box<dyn Embedder> =
        make_embedder(&cli.embedder, cli.model_dir.as_deref())?;

    eprintln!(
        "lynx: embedder={} db={}",
        embedder.name(),
        cli.db.display()
    );

    let conn = store::open(&cli.db)?;

    let stderr = io::stderr();
    let mut accepted = 0usize;
    let mut embedded_ok = 0usize;

    match &cli.input {
        Some(path) => {
            let f = File::open(path).map_err(|e| format!("open input {}: {e}", path.display()))?;
            let reader = BufReader::new(f);
            for rec in iter_jsonl(reader, stderr.lock()) {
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
            for rec in iter_jsonl(reader, stderr.lock()) {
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
    rec: &quati::AcceptedRecord,
) -> Result<(), String> {
    let vector = embedder.embed(&rec.excerpt)?;
    let hash = excerpt_hash(&rec.excerpt);
    store::upsert(
        conn,
        &rec.path,
        &hash,
        rec.source_hash.as_deref(),
        &vector,
    )
}

fn main() -> ExitCode {
    match run() {
        Ok((accepted, stored)) => {
            if accepted == 0 {
                // Nothing usable — still not a panic; non-zero helps pipelines notice empty feed.
                eprintln!("lynx: no accepted records (check excerptStatus=EXCERPT_OK)");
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
