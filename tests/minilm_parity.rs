//! MiniLM parity vs sentence-transformers reference (latent-lynx#24).
//!
//! Requires `--features candle` and `LYNX_MODEL_DIR` pointing at local weights.

use latent_lynx::embed::{make_embedder, Embedder};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Deserialize)]
struct ParityRef {
    canary_text: String,
    embedding_dim: usize,
    embedding: Vec<f32>,
    tolerance: Tolerance,
}

#[derive(Debug, Deserialize)]
struct Tolerance {
    min_cosine_similarity: f64,
    max_abs_diff: Option<f64>,
}

fn cosine_similarity(a: &[f32], b: &[f32]) -> f64 {
    let mut dot = 0.0f64;
    let mut na = 0.0f64;
    let mut nb = 0.0f64;
    for (x, y) in a.iter().zip(b.iter()) {
        let x = *x as f64;
        let y = *y as f64;
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 {
        return 0.0;
    }
    dot / (na.sqrt() * nb.sqrt())
}

fn max_abs_diff(a: &[f32], b: &[f32]) -> f64 {
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| ((*x as f64) - (*y as f64)).abs())
        .fold(0.0f64, f64::max)
}

#[test]
fn minilm_parity_canary_matches_sentence_transformers() {
    let model_dir = match std::env::var("LYNX_MODEL_DIR") {
        Ok(v) if !v.is_empty() => PathBuf::from(v),
        _ => {
            eprintln!("skip minilm_parity_canary: set LYNX_MODEL_DIR to local all-MiniLM-L6-v2");
            return;
        }
    };

    let ref_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/minilm_parity/parity_ref.json");
    let ref_json =
        std::fs::read_to_string(&ref_path).unwrap_or_else(|e| panic!("read parity_ref.json: {e}"));
    let reference: ParityRef =
        serde_json::from_str(&ref_json).unwrap_or_else(|e| panic!("parse parity_ref: {e}"));

    let embedder =
        make_embedder("candle", Some(&model_dir)).unwrap_or_else(|e| panic!("make_embedder: {e}"));
    let got = embedder
        .embed(&reference.canary_text)
        .unwrap_or_else(|e| panic!("embed: {e}"));

    assert_eq!(got.len(), reference.embedding_dim);
    assert_eq!(reference.embedding.len(), reference.embedding_dim);

    let cos = cosine_similarity(&got, &reference.embedding);
    assert!(
        cos >= reference.tolerance.min_cosine_similarity,
        "cosine {cos} < min {}",
        reference.tolerance.min_cosine_similarity
    );

    let mad = max_abs_diff(&got, &reference.embedding);
    if let Some(limit) = reference.tolerance.max_abs_diff {
        assert!(
            mad <= limit,
            "max_abs_diff {mad} > limit {limit} (cosine was {cos})"
        );
    } else {
        eprintln!(
            "parity measured max_abs_diff={mad} cosine={cos} — set tolerance.max_abs_diff in parity_ref.json after review"
        );
    }
}

#[test]
fn minilm_embed_batch_cpu_benchmark_smoke() {
    let model_dir = match std::env::var("LYNX_MODEL_DIR") {
        Ok(v) if !v.is_empty() => PathBuf::from(v),
        _ => return,
    };
    let embedder = make_embedder("candle", Some(&model_dir)).expect("embedder");
    let batch = [
        "short security excerpt",
        "another line for batch timing",
        "CVE-2024-0001 remote code execution advisory",
    ];
    let start = std::time::Instant::now();
    for t in batch {
        embedder.embed(t).expect("embed");
    }
    let elapsed = start.elapsed();
    let per = elapsed.as_secs_f64() / batch.len() as f64;
    eprintln!(
        "minilm cpu benchmark: {} texts in {:.3}s ({:.1} ms/text)",
        batch.len(),
        elapsed.as_secs_f64(),
        per * 1000.0
    );
}
