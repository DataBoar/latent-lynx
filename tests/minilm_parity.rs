//! MiniLM parity vs sentence-transformers reference (latent-lynx#24).
//!
//! Requires `--features candle` and `LYNX_MODEL_DIR` pointing at local weights.

use latent_lynx::embed::make_embedder;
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

/// One reference vector of `parity_ref_<id>.json` (M5.1, D5.1-5).
#[derive(Debug, Deserialize)]
struct MultiCase {
    id: String,
    role: String,
    text: String,
    embedding: Vec<f32>,
}

#[derive(Debug, Deserialize)]
struct MultiTolerance {
    min_cosine_similarity_per_text: f64,
}

#[derive(Debug, Deserialize)]
struct MultiRef {
    model_id: String,
    embedding_dim: usize,
    tolerance: MultiTolerance,
    cases: Vec<MultiCase>,
}

/// Bundles from `LYNX_MODEL_DIR`, `LYNX_MODEL_DIR_ALT` and `LYNX_RETRIEVAL_MODEL_DIRS` (`:`).
fn parity_bundle_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for var in ["LYNX_MODEL_DIR", "LYNX_MODEL_DIR_ALT"] {
        if let Ok(v) = std::env::var(var) {
            if !v.is_empty() {
                dirs.push(PathBuf::from(v));
            }
        }
    }
    if let Ok(v) = std::env::var("LYNX_RETRIEVAL_MODEL_DIRS") {
        dirs.extend(v.split(':').filter(|s| !s.is_empty()).map(PathBuf::from));
    }
    dirs.sort();
    dirs.dedup();
    dirs
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).expect("cosine is not NaN"));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// D5.1-5 (pesos): given `tests/fixtures/minilm_parity/parity_ref_<id>.json`, generated offline
/// with sentence-transformers by `scripts/gen_minilm_parity_ref.py --model-dir`, when the
/// `candle` embedder of each bundle in the environment embeds every text (`embed` for
/// passage, `embed_query` for query, both for `any`), then the cosine is >= 0.999 per text.
/// A registry bundle without fixture fails; no bundle in the environment prints NOT verified.
#[test]
fn d5_1_5_candidates_parity_per_text_vs_sentence_transformers() {
    let dirs = parity_bundle_dirs();
    if dirs.is_empty() {
        eprintln!("skip d5_1_5: no model dir — NOT verified");
        return;
    }
    let mut failures: Vec<String> = Vec::new();
    for dir in &dirs {
        let embedder =
            make_embedder("candle", Some(dir)).unwrap_or_else(|e| panic!("make_embedder: {e}"));
        let id = embedder.name();
        let ref_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(format!("tests/fixtures/minilm_parity/parity_ref_{id}.json"));
        let ref_json = std::fs::read_to_string(&ref_path)
            .unwrap_or_else(|e| panic!("{id}: parity fixture {}: {e}", ref_path.display()));
        let reference: MultiRef =
            serde_json::from_str(&ref_json).unwrap_or_else(|e| panic!("parse {id}: {e}"));
        assert_eq!(reference.model_id, id, "fixture model_id");
        let min_cos = reference.tolerance.min_cosine_similarity_per_text;
        assert!(min_cos >= 0.999, "tolerance must not be below 0.999");
        assert!(!reference.cases.is_empty(), "{id}: no cases");

        let mut by_role: std::collections::BTreeMap<&str, Vec<f64>> = Default::default();
        for case in &reference.cases {
            assert_eq!(case.embedding.len(), reference.embedding_dim);
            let calls: &[&str] = match case.role.as_str() {
                "passage" => &["passage"],
                "query" => &["query"],
                "any" => &["passage", "query"],
                other => panic!("{id}: unknown role {other}"),
            };
            for call in calls {
                let got = if *call == "query" {
                    embedder.embed_query(&case.text)
                } else {
                    embedder.embed(&case.text)
                }
                .unwrap_or_else(|e| panic!("{id} {} {call}: {e}", case.id));
                assert_eq!(got.len(), reference.embedding_dim);
                let cos = cosine_similarity(&got, &case.embedding);
                eprintln!("parity {id} {} {call} cos={cos:.9}", case.id);
                by_role.entry(call).or_default().push(cos);
                if cos < min_cos {
                    failures.push(format!(
                        "{id} {} {call} cos={cos:.6} < {min_cos}: {:?}",
                        case.id, case.text
                    ));
                }
            }
        }
        for (role, cosines) in by_role.iter_mut() {
            let min = cosines.iter().copied().fold(f64::INFINITY, f64::min);
            let n = cosines.len();
            let med = median(cosines);
            eprintln!("parity summary {id} {role}: n={n} min={min:.9} median={med:.9}");
        }
    }
    assert!(
        failures.is_empty(),
        "parity below threshold:\n{}",
        failures.join("\n")
    );
}
