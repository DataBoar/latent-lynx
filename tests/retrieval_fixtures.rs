//! Retrieval suite fixtures tests (D5.1-1 to D5.1-3).
//!
//! These tests run without weights and without the `candle` feature.
//! They verify the metrics calculations, fixture integrity, and selection rule.

mod retrieval_comum;
use retrieval_comum::{
    compute_query_metrics, escolher, issue56_no_topo, load_corpus, load_queries, load_resultados,
    sha256_file, ModelMetrics, Resultados, SliceMetrics,
};
use std::collections::HashMap;
use std::path::Path;

/// D5.1-1 (metrics, no weights): given a ranked list of ids and the relevant set,
/// when computing recall@1, recall@5, and mrr@10, then:
/// - relevant at 1st -> 1, 1, 1
/// - relevant at 3rd -> 0, 1, 1/3
/// - relevant at 7th -> 0, 0, 1/7
/// - absent from top 10 -> 0, 0, 0
/// - two relevants at positions 4 and 2 -> MRR uses 2nd position (0.5)
/// - empty ranking -> 0 and no panic
#[test]
fn d5_1_1_metrics_basic_cases() {
    // relevant at 1st
    let ranked = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let relevantes = vec!["a".to_string()];
    let m = compute_query_metrics(&ranked, &relevantes);
    assert!((m.recall_at_1 - 1.0).abs() < 1e-9);
    assert!((m.recall_at_5 - 1.0).abs() < 1e-9);
    assert!((m.mrr_at_10 - 1.0).abs() < 1e-9);

    // relevant at 3rd
    let ranked = vec!["b".to_string(), "c".to_string(), "a".to_string()];
    let m = compute_query_metrics(&ranked, &relevantes);
    assert!((m.recall_at_1 - 0.0).abs() < 1e-9);
    assert!((m.recall_at_5 - 1.0).abs() < 1e-9);
    assert!((m.mrr_at_10 - 1.0 / 3.0).abs() < 1e-9);

    // relevant at 7th
    let ranked = vec![
        "b".to_string(),
        "c".to_string(),
        "d".to_string(),
        "e".to_string(),
        "f".to_string(),
        "g".to_string(),
        "a".to_string(),
    ];
    let m = compute_query_metrics(&ranked, &relevantes);
    assert!((m.recall_at_1 - 0.0).abs() < 1e-9);
    assert!((m.recall_at_5 - 0.0).abs() < 1e-9);
    assert!((m.mrr_at_10 - 1.0 / 7.0).abs() < 1e-9);

    // absent from top 10
    let ranked: Vec<String> = (0..15).map(|i| format!("x{i}")).collect();
    let m = compute_query_metrics(&ranked, &relevantes);
    assert!((m.recall_at_1 - 0.0).abs() < 1e-9);
    assert!((m.recall_at_5 - 0.0).abs() < 1e-9);
    assert!((m.mrr_at_10 - 0.0).abs() < 1e-9);

    // two relevants at positions 4 and 2 -> MRR uses 2nd position (0.5)
    let ranked = vec![
        "x".to_string(),
        "a".to_string(),
        "y".to_string(),
        "b".to_string(),
    ];
    let relevantes = vec!["a".to_string(), "b".to_string()];
    let m = compute_query_metrics(&ranked, &relevantes);
    assert!((m.mrr_at_10 - 0.5).abs() < 1e-9);

    // empty ranking
    let ranked = vec![];
    let m = compute_query_metrics(&ranked, &relevantes);
    assert!((m.recall_at_1 - 0.0).abs() < 1e-9);
    assert!((m.recall_at_5 - 0.0).abs() < 1e-9);
    assert!((m.mrr_at_10 - 0.0).abs() < 1e-9);
}

/// D5.1-2 (fixture integrity, no weights): given the corpus, queries, and resultados.json,
/// then:
/// - corpus ids are unique and all records accepted by Lynx input
/// - every relevante exists in corpus
/// - each slice has >= 12 queries
/// - exactly 4 queries with origem: "issue-56"
/// - no query text equals an excerpt
/// - corpus_sha256 and queries_sha256 match the files
/// - baseline has results
#[test]
fn d5_1_2_fixture_integrity() {
    let corpus = load_corpus();
    let queries = load_queries();
    let resultados = load_resultados();

    // corpus ids are unique
    let mut ids = std::collections::HashSet::new();
    for rec in &corpus {
        assert!(ids.insert(&rec.id), "duplicate corpus id: {}", rec.id);
    }
    // all corpus records have non-empty excerpt (Lynx input requirement)
    for rec in &corpus {
        assert!(
            !rec.excerpt.trim().is_empty(),
            "empty excerpt for id: {}",
            rec.id
        );
    }

    // every relevante exists in corpus
    let corpus_ids: std::collections::HashSet<_> = corpus.iter().map(|c| &c.id).collect();
    for q in &queries {
        for rel in &q.relevantes {
            assert!(
                corpus_ids.contains(rel),
                "relevante {} not in corpus for qid {}",
                rel,
                q.qid
            );
        }
    }

    // each slice has >= 12 queries
    let mut counts: HashMap<String, usize> = HashMap::new();
    for q in &queries {
        *counts.entry(q.fatia.clone()).or_insert(0) += 1;
    }
    assert!(
        counts.get("pt-pt").copied().unwrap_or(0) >= 12,
        "pt-pt slice has < 12 queries"
    );
    assert!(
        counts.get("en-pt").copied().unwrap_or(0) >= 12,
        "en-pt slice has < 12 queries"
    );
    assert!(
        counts.get("en-en").copied().unwrap_or(0) >= 12,
        "en-en slice has < 12 queries"
    );

    // exactly 4 queries with origem: "issue-56"
    let issue56_count = queries
        .iter()
        .filter(|q| q.origem.as_deref() == Some("issue-56"))
        .count();
    assert_eq!(
        issue56_count, 4,
        "expected exactly 4 issue-56 queries, got {}",
        issue56_count
    );

    // no query text equals an excerpt
    let excerpts: std::collections::HashSet<_> = corpus.iter().map(|c| &c.excerpt).collect();
    for q in &queries {
        assert!(
            !excerpts.contains(&q.texto),
            "query text equals corpus excerpt for qid {}",
            q.qid
        );
    }

    // corpus_sha256 and queries_sha256 match the files
    let corpus_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/retrieval/corpus.jsonl");
    let queries_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/retrieval/queries.jsonl");
    assert_eq!(
        resultados.corpus_sha256,
        sha256_file(&corpus_path),
        "corpus_sha256 mismatch"
    );
    assert_eq!(
        resultados.queries_sha256,
        sha256_file(&queries_path),
        "queries_sha256 mismatch"
    );

    // baseline has results
    assert!(
        resultados.modelos.contains_key(&resultados.baseline),
        "baseline {} not in modelos",
        resultados.baseline
    );
    let baseline = &resultados.modelos[&resultados.baseline];
    assert!(baseline.pt_pt.n > 0, "baseline pt-pt has no queries");
    assert!(baseline.en_pt.n > 0, "baseline en-pt has no queries");
    assert!(baseline.en_en.n > 0, "baseline en-en has no queries");
}

/// D5.1-3 (selection rule, no weights): given synthetic results, when calling `escolher`, then:
/// - candidate losing 0.06 mrr@10 on en-en is not eligible
/// - candidate leaving one of the 4 issue-56 queries out of top 3 is not eligible
/// - candidate gaining +0.09 mrr@10 on pt-pt is not eligible
/// - with two eligible at 0.01 distance, L12 wins
/// - with e5 0.05 ahead, e5 wins
/// - no eligible -> None
/// - in versioned resultados.json, escolhido == escolher(resultados)
#[test]
fn d5_1_3_selection_rule() {
    // Baseline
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

    // Candidate losing 0.06 mrr@10 on en-en (threshold is -0.05)
    modelos.insert(
        "candidate_bad_en_en".to_string(),
        ModelMetrics {
            pt_pt: SliceMetrics {
                n: 12,
                recall_at_1: 0.6,
                recall_at_5: 0.9,
                mrr_at_10: 0.75,
            },
            en_pt: SliceMetrics {
                n: 12,
                recall_at_1: 0.5,
                recall_at_5: 0.8,
                mrr_at_10: 0.65,
            },
            en_en: SliceMetrics {
                n: 12,
                recall_at_1: 0.5,
                recall_at_5: 0.8,
                mrr_at_10: 0.64,
            }, // -0.06
            issue56_rank: issue56_no_topo(),
        },
    );
    let resultados = Resultados {
        suite_version: 1,
        corpus_sha256: "x".to_string(),
        queries_sha256: "x".to_string(),
        baseline: "candle-minilm-l6-v2".to_string(),
        escolhido: None,
        modelos: modelos.clone(),
    };
    assert_eq!(
        escolher(&resultados),
        None,
        "candidate with -0.06 en-en mrr should not be eligible"
    );

    // Candidate leaving one issue-56 query out of top 3
    let mut issue56 = issue56_no_topo();
    issue56.insert("q001".to_string(), Some(4)); // rank 4 > 3
    modelos.insert(
        "candidate_bad_issue56".to_string(),
        ModelMetrics {
            pt_pt: SliceMetrics {
                n: 12,
                recall_at_1: 0.6,
                recall_at_5: 0.9,
                mrr_at_10: 0.75,
            },
            en_pt: SliceMetrics {
                n: 12,
                recall_at_1: 0.5,
                recall_at_5: 0.8,
                mrr_at_10: 0.65,
            },
            en_en: SliceMetrics {
                n: 12,
                recall_at_1: 0.6,
                recall_at_5: 0.9,
                mrr_at_10: 0.7,
            },
            issue56_rank: issue56,
        },
    );
    let resultados = Resultados {
        suite_version: 1,
        corpus_sha256: "x".to_string(),
        queries_sha256: "x".to_string(),
        baseline: "candle-minilm-l6-v2".to_string(),
        escolhido: None,
        modelos: modelos.clone(),
    };
    assert_eq!(
        escolher(&resultados),
        None,
        "candidate with issue-56 query rank > 3 should not be eligible"
    );

    // Candidate gaining +0.09 mrr@10 on pt-pt (threshold is +0.10)
    modelos.insert(
        "candidate_low_pt_pt".to_string(),
        ModelMetrics {
            pt_pt: SliceMetrics {
                n: 12,
                recall_at_1: 0.55,
                recall_at_5: 0.85,
                mrr_at_10: 0.69,
            }, // +0.09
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
            },
            issue56_rank: issue56_no_topo(),
        },
    );
    let resultados = Resultados {
        suite_version: 1,
        corpus_sha256: "x".to_string(),
        queries_sha256: "x".to_string(),
        baseline: "candle-minilm-l6-v2".to_string(),
        escolhido: None,
        modelos: modelos.clone(),
    };
    assert_eq!(
        escolher(&resultados),
        None,
        "candidate with +0.09 pt-pt mrr should not be eligible"
    );

    // Two eligible at 0.01 distance -> L12 wins
    let mut modelos2 = HashMap::new();
    modelos2.insert(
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
    modelos2.insert(
        "candle-paraphrase-multilingual-minilm-l12-v2".to_string(),
        ModelMetrics {
            pt_pt: SliceMetrics {
                n: 12,
                recall_at_1: 0.65,
                recall_at_5: 0.9,
                mrr_at_10: 0.78,
            },
            en_pt: SliceMetrics {
                n: 12,
                recall_at_1: 0.55,
                recall_at_5: 0.85,
                mrr_at_10: 0.68,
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
    modelos2.insert(
        "candle-multilingual-e5-small".to_string(),
        ModelMetrics {
            pt_pt: SliceMetrics {
                n: 12,
                recall_at_1: 0.66,
                recall_at_5: 0.9,
                mrr_at_10: 0.80,
            },
            en_pt: SliceMetrics {
                n: 12,
                recall_at_1: 0.56,
                recall_at_5: 0.85,
                mrr_at_10: 0.70,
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
    let resultados = Resultados {
        suite_version: 1,
        corpus_sha256: "x".to_string(),
        queries_sha256: "x".to_string(),
        baseline: "candle-minilm-l6-v2".to_string(),
        escolhido: None,
        modelos: modelos2,
    };
    assert_eq!(
        escolher(&resultados),
        Some("candle-paraphrase-multilingual-minilm-l12-v2".to_string()),
        "L12 should win when tie <= 0.02"
    );

    // e5 0.05 ahead -> e5 wins
    let mut modelos3 = HashMap::new();
    modelos3.insert(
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
    modelos3.insert(
        "candle-paraphrase-multilingual-minilm-l12-v2".to_string(),
        ModelMetrics {
            pt_pt: SliceMetrics {
                n: 12,
                recall_at_1: 0.6,
                recall_at_5: 0.85,
                mrr_at_10: 0.72,
            },
            en_pt: SliceMetrics {
                n: 12,
                recall_at_1: 0.5,
                recall_at_5: 0.8,
                mrr_at_10: 0.62,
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
    modelos3.insert(
        "candle-multilingual-e5-small".to_string(),
        ModelMetrics {
            pt_pt: SliceMetrics {
                n: 12,
                recall_at_1: 0.7,
                recall_at_5: 0.95,
                mrr_at_10: 0.85,
            },
            en_pt: SliceMetrics {
                n: 12,
                recall_at_1: 0.6,
                recall_at_5: 0.9,
                mrr_at_10: 0.75,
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
    let resultados = Resultados {
        suite_version: 1,
        corpus_sha256: "x".to_string(),
        queries_sha256: "x".to_string(),
        baseline: "candle-minilm-l6-v2".to_string(),
        escolhido: None,
        modelos: modelos3,
    };
    assert_eq!(
        escolher(&resultados),
        Some("candle-multilingual-e5-small".to_string()),
        "e5 should win when ahead by > 0.02"
    );

    // Same e5-wins case, but e5 has no rank for one issue-56 query: not eligible, L12 wins
    let mut incompleto = resultados.clone();
    incompleto
        .modelos
        .get_mut("candle-multilingual-e5-small")
        .expect("e5")
        .issue56_rank
        .remove("q021");
    assert_eq!(
        escolher(&incompleto),
        Some("candle-paraphrase-multilingual-minilm-l12-v2".to_string()),
        "candidate without one of the 4 issue-56 ranks should not be eligible"
    );

    // No eligible -> None
    let mut modelos4 = HashMap::new();
    modelos4.insert(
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
    modelos4.insert(
        "candidate_weak".to_string(),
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
                mrr_at_10: 0.55,
            }, // +0.05 only
            en_en: SliceMetrics {
                n: 12,
                recall_at_1: 0.6,
                recall_at_5: 0.9,
                mrr_at_10: 0.7,
            },
            issue56_rank: issue56_no_topo(),
        },
    );
    let resultados = Resultados {
        suite_version: 1,
        corpus_sha256: "x".to_string(),
        queries_sha256: "x".to_string(),
        baseline: "candle-minilm-l6-v2".to_string(),
        escolhido: None,
        modelos: modelos4,
    };
    assert_eq!(
        escolher(&resultados),
        None,
        "no eligible candidate should return None"
    );

    // In versioned resultados.json, escolhido == escolher(resultados)
    let resultados_file = load_resultados();
    let chosen = escolher(&resultados_file);
    assert_eq!(
        resultados_file.escolhido, chosen,
        "escolhido in resultados.json must match escolher() output"
    );
}
