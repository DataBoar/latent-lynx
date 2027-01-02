//! Common retrieval suite utilities: fixtures, metrics, selection rule, executor.
//!
//! Used by `retrieval_fixtures.rs` (no weights, no features) and
//! `retrieval_suite.rs` (requires `candle` feature and weights).
#![allow(dead_code)]

use latent_lynx::embed::{make_embedder, KNOWN_MODELS};
use latent_lynx::store::{open, query, upsert, DocumentUpsert};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use tempfile::NamedTempFile;

/// Baseline of the selection rule.
pub const L6_ID: &str = "candle-minilm-l6-v2";

/// The 4 issue-56 queries (D5.3-2 checks them against queries.jsonl).
pub const ISSUE56_QIDS: [&str; 4] = ["q001", "q041", "q042", "q043"];

/// A single document in the retrieval corpus.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CorpusRecord {
    pub id: String,
    /// "pt" | "en"; empty when the file predates suite v2 (D5.3-1 reports it).
    #[serde(default)]
    pub idioma: String,
    pub excerpt: String,
}

/// A single query in the retrieval suite.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct QueryRecord {
    pub qid: String,
    pub fatia: String, // "pt-pt" | "en-pt" | "en-en"
    pub texto: String,
    pub relevantes: Vec<String>,
    /// Ids a hasty reader would take for the answer; empty when the file predates suite v2.
    #[serde(default)]
    pub vizinhos: Vec<String>,
    pub origem: Option<String>,
}

/// Metrics for a single slice (fatia).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SliceMetrics {
    pub n: usize,
    #[serde(rename = "recall@1")]
    pub recall_at_1: f64,
    #[serde(rename = "recall@5")]
    pub recall_at_5: f64,
    #[serde(rename = "mrr@10")]
    pub mrr_at_10: f64,
}

/// All metrics for a model.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelMetrics {
    #[serde(rename = "pt-pt")]
    pub pt_pt: SliceMetrics,
    #[serde(rename = "en-pt")]
    pub en_pt: SliceMetrics,
    #[serde(rename = "en-en")]
    pub en_en: SliceMetrics,
    pub issue56_rank: HashMap<String, Option<usize>>,
}

/// The resultados.json file structure.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Resultados {
    pub suite_version: u32,
    pub corpus_sha256: String,
    pub queries_sha256: String,
    pub baseline: String,
    pub escolhido: Option<String>,
    pub modelos: HashMap<String, ModelMetrics>,
}

/// Load corpus.jsonl from the fixtures directory.
pub fn load_corpus() -> Vec<CorpusRecord> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/retrieval/corpus.jsonl");
    let content =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read corpus.jsonl: {e}"));
    content
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("parse corpus line: {e}")))
        .collect()
}

/// Load queries.jsonl from the fixtures directory.
pub fn load_queries() -> Vec<QueryRecord> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/retrieval/queries.jsonl");
    let content =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read queries.jsonl: {e}"));
    content
        .lines()
        .map(|line| {
            serde_json::from_str(line).unwrap_or_else(|e| panic!("parse queries line: {e}"))
        })
        .collect()
}

/// Load resultados.json from the fixtures directory.
pub fn load_resultados() -> Resultados {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/retrieval/resultados.json");
    let content =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read resultados.json: {e}"));
    serde_json::from_str(&content).unwrap_or_else(|e| panic!("parse resultados.json: {e}"))
}

/// Compute SHA256 of a file.
pub fn sha256_file(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    let content = std::fs::read(path).unwrap_or_else(|e| panic!("read file for sha256: {e}"));
    hex::encode(Sha256::digest(&content))
}

/// Calculate recall@k for a single query.
pub fn recall_at_k(ranked: &[String], relevantes: &[String], k: usize) -> f64 {
    if relevantes.is_empty() {
        return 0.0;
    }
    let top_k: std::collections::HashSet<_> = ranked.iter().take(k).collect();
    let hits = relevantes.iter().filter(|r| top_k.contains(r)).count();
    hits as f64 / relevantes.len() as f64
}

/// Calculate MRR@10 for a single query.
pub fn mrr_at_10(ranked: &[String], relevantes: &[String]) -> f64 {
    for (i, doc_id) in ranked.iter().take(10).enumerate() {
        if relevantes.contains(doc_id) {
            return 1.0 / (i + 1) as f64;
        }
    }
    0.0
}

/// Metrics for a single query result.
#[derive(Debug, Clone)]
pub struct QueryMetrics {
    pub recall_at_1: f64,
    pub recall_at_5: f64,
    pub mrr_at_10: f64,
    pub issue56_rank: Option<usize>,
}

/// Compute metrics for a single query.
pub fn compute_query_metrics(ranked: &[String], relevantes: &[String]) -> QueryMetrics {
    QueryMetrics {
        recall_at_1: recall_at_k(ranked, relevantes, 1),
        recall_at_5: recall_at_k(ranked, relevantes, 5),
        mrr_at_10: mrr_at_10(ranked, relevantes),
        issue56_rank: None,
    }
}

/// Compute metrics for all queries in a slice.
pub fn compute_slice_metrics(
    queries: &[QueryRecord],
    rankings: &HashMap<String, Vec<String>>,
) -> SliceMetrics {
    let mut sum_recall_1 = 0.0;
    let mut sum_recall_5 = 0.0;
    let mut sum_mrr_10 = 0.0;
    let n = queries.len();

    for q in queries {
        let ranked = rankings.get(&q.qid).cloned().unwrap_or_default();
        sum_recall_1 += recall_at_k(&ranked, &q.relevantes, 1);
        sum_recall_5 += recall_at_k(&ranked, &q.relevantes, 5);
        sum_mrr_10 += mrr_at_10(&ranked, &q.relevantes);
    }

    let n_f64 = n as f64;
    SliceMetrics {
        n,
        recall_at_1: if n_f64 > 0.0 {
            sum_recall_1 / n_f64
        } else {
            0.0
        },
        recall_at_5: if n_f64 > 0.0 {
            sum_recall_5 / n_f64
        } else {
            0.0
        },
        mrr_at_10: if n_f64 > 0.0 { sum_mrr_10 / n_f64 } else { 0.0 },
    }
}

/// Compute metrics for all slices.
pub fn compute_all_metrics(
    queries: &[QueryRecord],
    rankings: &HashMap<String, Vec<String>>,
) -> ModelMetrics {
    let pt_pt: Vec<_> = queries
        .iter()
        .filter(|q| q.fatia == "pt-pt")
        .cloned()
        .collect();
    let en_pt: Vec<_> = queries
        .iter()
        .filter(|q| q.fatia == "en-pt")
        .cloned()
        .collect();
    let en_en: Vec<_> = queries
        .iter()
        .filter(|q| q.fatia == "en-en")
        .cloned()
        .collect();

    let mut issue56_rank = HashMap::new();
    for q in queries {
        if q.origem.as_deref() == Some("issue-56") {
            let ranked = rankings.get(&q.qid).cloned().unwrap_or_default();
            let rank = ranked
                .iter()
                .position(|id| q.relevantes.contains(id))
                .map(|pos| pos + 1);
            issue56_rank.insert(q.qid.clone(), rank);
        }
    }

    ModelMetrics {
        pt_pt: compute_slice_metrics(&pt_pt, rankings),
        en_pt: compute_slice_metrics(&en_pt, rankings),
        en_en: compute_slice_metrics(&en_en, rankings),
        issue56_rank,
    }
}

/// Synthetic `issue56_rank`: the 4 issue-56 queries at rank 1.
pub fn issue56_no_topo() -> HashMap<String, Option<usize>> {
    ISSUE56_QIDS
        .into_iter()
        .map(|qid| (qid.to_string(), Some(1)))
        .collect()
}

/// Fill in the registry models missing from a synthetic result with the baseline metrics.
/// They gain nothing over the baseline, so they are measured but never eligible.
pub fn completar_registro(modelos: &mut HashMap<String, ModelMetrics>, baseline: &str) {
    let base = modelos[baseline].clone();
    for m in KNOWN_MODELS {
        modelos
            .entry(m.id.to_string())
            .or_insert_with(|| base.clone());
    }
}

/// Condition 5 of the selection rule, for one query: the target is in the top 3.
pub fn no_top_3(rank: Option<usize>) -> bool {
    rank.is_some_and(|r| r <= 3)
}

/// Slack for floating point rounding in the comparisons of the suite.
pub const FOLGA: f64 = 1e-12;

/// Selection rule for choosing the best model (DM5.1-c, `docs/desenho/M5.3.md`).
/// Returns `Some(id)` of the chosen model, or `None` if no eligible model or if any
/// registry model was not measured.
pub fn escolher(resultados: &Resultados) -> Option<String> {
    if KNOWN_MODELS
        .iter()
        .any(|m| !resultados.modelos.contains_key(m.id))
    {
        return None;
    }
    let baseline_id = &resultados.baseline;
    let baseline = resultados.modelos.get(baseline_id)?;

    let mut eligible: Vec<(&String, &ModelMetrics)> = Vec::new();

    for (id, metrics) in &resultados.modelos {
        if id == baseline_id {
            continue;
        }

        // Condition 1: mrr@10(pt-pt) ≥ baseline + 0.10
        if metrics.pt_pt.mrr_at_10 < baseline.pt_pt.mrr_at_10 + 0.10 - FOLGA {
            continue;
        }
        // Condition 2: mrr@10(en-pt) ≥ baseline + 0.10
        if metrics.en_pt.mrr_at_10 < baseline.en_pt.mrr_at_10 + 0.10 - FOLGA {
            continue;
        }
        // Condition 3: mrr@10(en-en) ≥ baseline - 0.05
        if metrics.en_en.mrr_at_10 < baseline.en_en.mrr_at_10 - 0.05 - FOLGA {
            continue;
        }
        // Condition 4: recall@5(en-en) ≥ baseline - 1/n
        let n_en_en = baseline.en_en.n as f64;
        if n_en_en > 0.0
            && metrics.en_en.recall_at_5 < baseline.en_en.recall_at_5 - 1.0 / n_en_en - FOLGA
        {
            continue;
        }
        // Condition 5: all 4 issue-56 queries have target in top 3 (a missing rank fails)
        if !ISSUE56_QIDS
            .iter()
            .all(|qid| no_top_3(metrics.issue56_rank.get(*qid).copied().flatten()))
        {
            continue;
        }

        eligible.push((id, metrics));
    }

    if eligible.is_empty() {
        return None;
    }

    // Among eligible, pick highest average mrr@10 on pt-pt and en-pt
    eligible.sort_by(|a, b| {
        let avg_a = (a.1.pt_pt.mrr_at_10 + a.1.en_pt.mrr_at_10) / 2.0;
        let avg_b = (b.1.pt_pt.mrr_at_10 + b.1.en_pt.mrr_at_10) / 2.0;
        avg_b
            .partial_cmp(&avg_a)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let best = &eligible[0];
    let best_avg = (best.1.pt_pt.mrr_at_10 + best.1.en_pt.mrr_at_10) / 2.0;

    // If tie ≤ 0.02, prefer L12 (no prefixes, truncates at 128)
    const TIE_THRESHOLD: f64 = 0.02 + FOLGA;
    if eligible.len() > 1 {
        let second_avg = (eligible[1].1.pt_pt.mrr_at_10 + eligible[1].1.en_pt.mrr_at_10) / 2.0;
        if (best_avg - second_avg).abs() <= TIE_THRESHOLD {
            // Prefer L12
            for (id, _) in &eligible {
                if *id == "candle-paraphrase-multilingual-minilm-l12-v2" {
                    return Some((*id).clone());
                }
            }
        }
    }

    Some((*best.0).clone())
}

/// Build the report with only the models measured in this run and the sha256 of the current files.
pub fn montar_relatorio(modelos: HashMap<String, ModelMetrics>) -> Resultados {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/retrieval");
    let mut relatorio = Resultados {
        suite_version: 2,
        corpus_sha256: sha256_file(&dir.join("corpus.jsonl")),
        queries_sha256: sha256_file(&dir.join("queries.jsonl")),
        baseline: L6_ID.to_string(),
        escolhido: None,
        modelos,
    };
    relatorio.escolhido = escolher(&relatorio);
    relatorio
}

/// Per slice, how many queries have a better and a worse mrr@10 in `candidato` than in `base`.
pub fn melhoraram_pioraram(
    queries: &[QueryRecord],
    base: &HashMap<String, Vec<String>>,
    candidato: &HashMap<String, Vec<String>>,
) -> [(&'static str, usize, usize); 3] {
    ["pt-pt", "en-pt", "en-en"].map(|fatia| {
        let (mut melhor, mut pior) = (0, 0);
        for q in queries.iter().filter(|q| q.fatia == fatia) {
            let b = mrr_at_10(&base[&q.qid], &q.relevantes);
            let c = mrr_at_10(&candidato[&q.qid], &q.relevantes);
            melhor += usize::from(c > b);
            pior += usize::from(c < b);
        }
        (fatia, melhor, pior)
    })
}

/// Executor: runs the retrieval suite against a model.
/// Indexes the corpus using `embed` (document/passage role) and the queries using `embed_query` (query role).
/// Returns rankings: HashMap<qid, Vec<doc_id>> where doc_ids are sorted by distance (closest first).
pub fn run_executor(
    model_dir: &Path,
    queries: &[QueryRecord],
    corpus: &[CorpusRecord],
) -> HashMap<String, Vec<String>> {
    // Create embedder
    let embedder =
        make_embedder("candle", Some(model_dir)).unwrap_or_else(|e| panic!("make_embedder: {e}"));

    // Create temporary database
    let tmp = NamedTempFile::new().unwrap_or_else(|e| panic!("tempfile: {e}"));
    let conn = open(tmp.path()).unwrap_or_else(|e| panic!("open db: {e}"));

    // Index corpus: use embed (document/passage mode)
    for rec in corpus {
        let vector = embedder
            .embed(&rec.excerpt)
            .unwrap_or_else(|e| panic!("embed {}: {e}", rec.id));
        let excerpt_hash = {
            use sha2::{Digest, Sha256};
            hex::encode(Sha256::digest(rec.excerpt.as_bytes()))
        };
        let doc = DocumentUpsert {
            path: rec.id.clone(),
            excerpt: rec.excerpt.clone(),
            excerpt_hash,
            source_hash: None,
            chunk_index: 0,
            parent_id: None,
            ..Default::default()
        };
        upsert(&conn, &doc, &vector).unwrap_or_else(|e| panic!("upsert {}: {e}", rec.id));
    }

    // Write manifest (required for query to work with check_index_fresh if needed)
    // We don't have the weights_sha256 here, but the test doesn't check freshness
    // Let's get it from the embedder if available
    let embed_model = embedder.name();
    let weights_sha = embedder.weights_sha256();
    let fingerprint_lines: Vec<String> = corpus
        .iter()
        .map(|rec| {
            use sha2::{Digest, Sha256};
            let excerpt_hash = hex::encode(Sha256::digest(rec.excerpt.as_bytes()));
            format!("{}\t\t{}", rec.id, excerpt_hash)
        })
        .collect();
    latent_lynx::store::write_manifest(&conn, None, embed_model, weights_sha, &fingerprint_lines)
        .unwrap_or_else(|e| panic!("write_manifest: {e}"));

    // Run queries: use embed_query (query mode, applies query_prefix per model registry)
    let mut rankings = HashMap::new();
    for q in queries {
        let query_vec = embedder
            .embed_query(&q.texto)
            .unwrap_or_else(|e| panic!("embed_query {}: {e}", q.qid));
        let hits = query(&conn, &query_vec, 10).unwrap_or_else(|e| panic!("query {}: {e}", q.qid));
        let ranked_ids: Vec<String> = hits.into_iter().map(|h| h.id).collect();
        rankings.insert(q.qid.clone(), ranked_ids);
    }

    rankings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_recall_at_1() {
        assert_eq!(
            recall_at_k(
                &["a".to_string(), "b".to_string(), "c".to_string()],
                &["a".to_string()],
                1
            ),
            1.0
        );
        assert_eq!(
            recall_at_k(
                &["b".to_string(), "a".to_string(), "c".to_string()],
                &["a".to_string()],
                1
            ),
            0.0
        );
        assert_eq!(
            recall_at_k(
                &["a".to_string(), "b".to_string(), "c".to_string()],
                &["a".to_string(), "b".to_string()],
                1
            ),
            0.5
        );
        assert_eq!(recall_at_k(&[] as &[String], &["a".to_string()], 1), 0.0);
        assert_eq!(recall_at_k(&["a".to_string()], &[] as &[String], 1), 0.0);
    }

    #[test]
    fn metrics_recall_at_5() {
        assert_eq!(
            recall_at_k(
                &[
                    "a".to_string(),
                    "b".to_string(),
                    "c".to_string(),
                    "d".to_string(),
                    "e".to_string()
                ],
                &["a".to_string()],
                5
            ),
            1.0
        );
        assert_eq!(
            recall_at_k(
                &[
                    "b".to_string(),
                    "c".to_string(),
                    "d".to_string(),
                    "e".to_string(),
                    "f".to_string()
                ],
                &["a".to_string()],
                5
            ),
            0.0
        );
        assert_eq!(
            recall_at_k(
                &[
                    "a".to_string(),
                    "b".to_string(),
                    "c".to_string(),
                    "d".to_string(),
                    "e".to_string()
                ],
                &["a".to_string(), "c".to_string(), "e".to_string()],
                5
            ),
            1.0
        );
        assert_eq!(
            recall_at_k(
                &["a".to_string(), "b".to_string()],
                &["a".to_string(), "b".to_string(), "c".to_string()],
                5
            ),
            2.0 / 3.0
        );
    }

    #[test]
    fn metrics_mrr_at_10() {
        assert!(
            (mrr_at_10(
                &["a".to_string(), "b".to_string(), "c".to_string()],
                &["a".to_string()]
            ) - 1.0)
                .abs()
                < 1e-9
        );
        assert!(
            (mrr_at_10(
                &["b".to_string(), "a".to_string(), "c".to_string()],
                &["a".to_string()]
            ) - 1.0 / 2.0)
                .abs()
                < 1e-9
        );
        assert!(
            (mrr_at_10(
                &["b".to_string(), "c".to_string(), "a".to_string()],
                &["a".to_string()]
            ) - 1.0 / 3.0)
                .abs()
                < 1e-9
        );
        assert!(
            (mrr_at_10(
                &[
                    "b".to_string(),
                    "c".to_string(),
                    "d".to_string(),
                    "e".to_string(),
                    "f".to_string(),
                    "g".to_string(),
                    "h".to_string(),
                    "i".to_string(),
                    "j".to_string(),
                    "a".to_string()
                ],
                &["a".to_string()]
            ) - 1.0 / 10.0)
                .abs()
                < 1e-9
        );
        assert_eq!(
            mrr_at_10(
                &[
                    "b".to_string(),
                    "c".to_string(),
                    "d".to_string(),
                    "e".to_string(),
                    "f".to_string(),
                    "g".to_string(),
                    "h".to_string(),
                    "i".to_string(),
                    "j".to_string(),
                    "k".to_string()
                ],
                &["a".to_string()]
            ),
            0.0
        );
        assert_eq!(mrr_at_10(&[] as &[String], &["a".to_string()]), 0.0);
        // Two relevants at positions 4 and 2 -> MRR uses position 2 (0.5)
        assert!(
            (mrr_at_10(
                &[
                    "x".to_string(),
                    "a".to_string(),
                    "y".to_string(),
                    "b".to_string()
                ],
                &["a".to_string(), "b".to_string()]
            ) - 0.5)
                .abs()
                < 1e-9
        );
    }

    #[test]
    fn escolher_no_eligible() {
        let mut modelos = HashMap::new();
        modelos.insert(
            "baseline".to_string(),
            ModelMetrics {
                pt_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.5,
                    recall_at_5: 0.8,
                    mrr_at_10: 0.6,
                },
                en_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.4,
                    recall_at_5: 0.7,
                    mrr_at_10: 0.5,
                },
                en_en: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.7,
                },
                issue56_rank: issue56_no_topo(),
            },
        );
        modelos.insert(
            "candidate".to_string(),
            ModelMetrics {
                pt_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.5,
                    recall_at_5: 0.8,
                    mrr_at_10: 0.65,
                }, // +0.05 only
                en_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.4,
                    recall_at_5: 0.7,
                    mrr_at_10: 0.6,
                }, // +0.10
                en_en: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.7,
                }, // no regression
                issue56_rank: issue56_no_topo(),
            },
        );
        completar_registro(&mut modelos, "baseline");
        let resultados = Resultados {
            suite_version: 1,
            corpus_sha256: "x".to_string(),
            queries_sha256: "x".to_string(),
            baseline: "baseline".to_string(),
            escolhido: None,
            modelos,
        };
        assert_eq!(escolher(&resultados), None);
    }

    #[test]
    fn escolher_loses_en_en_mrr() {
        let mut modelos = HashMap::new();
        modelos.insert(
            "baseline".to_string(),
            ModelMetrics {
                pt_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.5,
                    recall_at_5: 0.8,
                    mrr_at_10: 0.6,
                },
                en_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.4,
                    recall_at_5: 0.7,
                    mrr_at_10: 0.5,
                },
                en_en: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.7,
                },
                issue56_rank: issue56_no_topo(),
            },
        );
        modelos.insert(
            "candidate".to_string(),
            ModelMetrics {
                pt_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.75,
                }, // +0.15
                en_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.5,
                    recall_at_5: 0.8,
                    mrr_at_10: 0.65,
                }, // +0.15
                en_en: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.5,
                    recall_at_5: 0.8,
                    mrr_at_10: 0.62,
                }, // -0.08 (< -0.05)
                issue56_rank: issue56_no_topo(),
            },
        );
        completar_registro(&mut modelos, "baseline");
        let resultados = Resultados {
            suite_version: 1,
            corpus_sha256: "x".to_string(),
            queries_sha256: "x".to_string(),
            baseline: "baseline".to_string(),
            escolhido: None,
            modelos,
        };
        assert_eq!(escolher(&resultados), None);
    }

    #[test]
    fn escolher_issue56_out_of_top3() {
        let mut issue56 = issue56_no_topo();
        issue56.insert("q001".to_string(), Some(4)); // rank 4 > 3

        let mut modelos = HashMap::new();
        modelos.insert(
            "baseline".to_string(),
            ModelMetrics {
                pt_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.5,
                    recall_at_5: 0.8,
                    mrr_at_10: 0.6,
                },
                en_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.4,
                    recall_at_5: 0.7,
                    mrr_at_10: 0.5,
                },
                en_en: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.7,
                },
                issue56_rank: issue56_no_topo(),
            },
        );
        modelos.insert(
            "candidate".to_string(),
            ModelMetrics {
                pt_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.75,
                }, // +0.15
                en_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.5,
                    recall_at_5: 0.8,
                    mrr_at_10: 0.65,
                }, // +0.15
                en_en: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.7,
                }, // same
                issue56_rank: issue56,
            },
        );
        completar_registro(&mut modelos, "baseline");
        let resultados = Resultados {
            suite_version: 1,
            corpus_sha256: "x".to_string(),
            queries_sha256: "x".to_string(),
            baseline: "baseline".to_string(),
            escolhido: None,
            modelos,
        };
        assert_eq!(escolher(&resultados), None);
    }

    #[test]
    fn escolher_tie_goes_to_l12() {
        let mut modelos = HashMap::new();
        modelos.insert(
            "candle-minilm-l6-v2".to_string(),
            ModelMetrics {
                pt_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.5,
                    recall_at_5: 0.8,
                    mrr_at_10: 0.6,
                },
                en_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.4,
                    recall_at_5: 0.7,
                    mrr_at_10: 0.5,
                },
                en_en: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.7,
                },
                issue56_rank: issue56_no_topo(),
            },
        );
        modelos.insert(
            "candle-paraphrase-multilingual-minilm-l12-v2".to_string(),
            ModelMetrics {
                pt_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.65,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.78,
                }, // +0.18
                en_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.55,
                    recall_at_5: 0.85,
                    mrr_at_10: 0.68,
                }, // +0.18
                en_en: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.7,
                }, // same
                issue56_rank: issue56_no_topo(),
            },
        );
        modelos.insert(
            "candle-multilingual-e5-small".to_string(),
            ModelMetrics {
                pt_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.66,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.80,
                }, // +0.20
                en_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.56,
                    recall_at_5: 0.85,
                    mrr_at_10: 0.70,
                }, // +0.20
                en_en: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.7,
                }, // same
                issue56_rank: issue56_no_topo(),
            },
        );
        let resultados = Resultados {
            suite_version: 1,
            corpus_sha256: "x".to_string(),
            queries_sha256: "x".to_string(),
            baseline: "candle-minilm-l6-v2".to_string(),
            escolhido: None,
            modelos,
        };
        // Both L12 and e5 have avg mrr 0.74 vs 0.75 -> difference 0.01 <= 0.02, should pick L12
        assert_eq!(
            escolher(&resultados),
            Some("candle-paraphrase-multilingual-minilm-l12-v2".to_string())
        );
    }

    #[test]
    fn escolher_e5_wins_by_more_than_0_02() {
        let mut modelos = HashMap::new();
        modelos.insert(
            "candle-minilm-l6-v2".to_string(),
            ModelMetrics {
                pt_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.5,
                    recall_at_5: 0.8,
                    mrr_at_10: 0.6,
                },
                en_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.4,
                    recall_at_5: 0.7,
                    mrr_at_10: 0.5,
                },
                en_en: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.7,
                },
                issue56_rank: issue56_no_topo(),
            },
        );
        modelos.insert(
            "candle-paraphrase-multilingual-minilm-l12-v2".to_string(),
            ModelMetrics {
                pt_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.85,
                    mrr_at_10: 0.72,
                }, // +0.12
                en_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.5,
                    recall_at_5: 0.8,
                    mrr_at_10: 0.62,
                }, // +0.12
                en_en: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.7,
                }, // same
                issue56_rank: issue56_no_topo(),
            },
        );
        modelos.insert(
            "candle-multilingual-e5-small".to_string(),
            ModelMetrics {
                pt_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.7,
                    recall_at_5: 0.95,
                    mrr_at_10: 0.85,
                }, // +0.25
                en_pt: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.75,
                }, // +0.25
                en_en: SliceMetrics {
                    n: 12,
                    recall_at_1: 0.6,
                    recall_at_5: 0.9,
                    mrr_at_10: 0.7,
                }, // same
                issue56_rank: issue56_no_topo(),
            },
        );
        let resultados = Resultados {
            suite_version: 1,
            corpus_sha256: "x".to_string(),
            queries_sha256: "x".to_string(),
            baseline: "candle-minilm-l6-v2".to_string(),
            escolhido: None,
            modelos,
        };
        // e5 avg = 0.8, L12 avg = 0.67, diff = 0.13 > 0.02, should pick e5
        assert_eq!(
            escolher(&resultados),
            Some("candle-multilingual-e5-small".to_string())
        );
    }
}
