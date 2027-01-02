//! Retrieval suite fixtures tests (D5.1-1 to D5.1-3, D5.3-1 to D5.3-6 and D5.3-8).
//!
//! These tests run without weights and without the `candle` feature.
//! They verify the metrics calculations, fixture integrity, and selection rule.

mod retrieval_comum;
use retrieval_comum::{
    completar_registro, compute_query_metrics, escolher, issue56_no_topo, load_corpus,
    load_queries, load_resultados, melhoraram_pioraram, montar_relatorio, sha256_file,
    ModelMetrics, QueryRecord, Resultados, SliceMetrics, L6_ID,
};
use std::collections::{HashMap, HashSet};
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
    completar_registro(&mut modelos, L6_ID);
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
    completar_registro(&mut modelos, L6_ID);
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
    completar_registro(&mut modelos, L6_ID);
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
        .remove("q041");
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
    completar_registro(&mut modelos4, L6_ID);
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

/// D5.3-1 (suite v2 integrity, no weights): given the corpus and the queries, then:
/// - 140 records in pt and 60 in en, 40 queries per slice, unique qids
/// - each query has a relevante, all in the language of the slice
/// - each query has >= 2 distinct vizinhos, all in the corpus, none of them a relevante
/// - each en-pt query has a vizinho in en
/// - pt-pt and en-pt share no targets
///
/// Unique corpus ids, existing relevantes and both sha256 stay in D5.1-2.
#[test]
fn d5_3_1_suite_v2_integrity() {
    let corpus = load_corpus();
    let queries = load_queries();
    let mut erros: Vec<String> = Vec::new();

    for (idioma, esperado) in [("pt", 140), ("en", 60)] {
        let n = corpus.iter().filter(|c| c.idioma == idioma).count();
        if n != esperado {
            erros.push(format!("expected {esperado} {idioma} records, got {n}"));
        }
    }
    for fatia in ["pt-pt", "en-pt", "en-en"] {
        let n = queries.iter().filter(|q| q.fatia == fatia).count();
        if n != 40 {
            erros.push(format!("expected 40 {fatia} queries, got {n}"));
        }
    }
    if corpus.len() != 200 || queries.len() != 120 {
        erros.push(format!(
            "expected 200 records and 120 queries, got {} and {}",
            corpus.len(),
            queries.len()
        ));
    }

    let idiomas: HashMap<&str, &str> = corpus
        .iter()
        .map(|c| (c.id.as_str(), c.idioma.as_str()))
        .collect();
    let mut qids = HashSet::new();
    for q in &queries {
        let qid = &q.qid;
        if !qids.insert(qid) {
            erros.push(format!("{qid}: duplicate qid"));
        }
        if q.relevantes.is_empty() {
            erros.push(format!("{qid}: no relevantes"));
        }
        let idioma_alvo = if q.fatia == "en-en" { "en" } else { "pt" };
        for id in &q.relevantes {
            let idioma = idiomas.get(id.as_str()).copied();
            if idioma != Some(idioma_alvo) {
                erros.push(format!(
                    "{qid}: relevante {id} should be {idioma_alvo}, got {idioma:?}"
                ));
            }
        }
        let vizinhos: HashSet<_> = q.vizinhos.iter().collect();
        if vizinhos.len() < 2 {
            erros.push(format!("{qid}: {} vizinhos, expected >= 2", vizinhos.len()));
        }
        for id in &q.vizinhos {
            if !idiomas.contains_key(id.as_str()) {
                erros.push(format!("{qid}: vizinho {id} not in corpus"));
            }
            if q.relevantes.contains(id) {
                erros.push(format!("{qid}: vizinho {id} is also a relevante"));
            }
        }
        if q.fatia == "en-pt"
            && !q
                .vizinhos
                .iter()
                .any(|id| idiomas.get(id.as_str()) == Some(&"en"))
        {
            erros.push(format!("{qid}: en-pt query without a vizinho in en"));
        }
    }

    let alvos = |fatia: &str| -> HashSet<&String> {
        queries
            .iter()
            .filter(|q| q.fatia == fatia)
            .flat_map(|q| &q.relevantes)
            .collect()
    };
    for id in alvos("pt-pt").intersection(&alvos("en-pt")) {
        erros.push(format!("{id} is a target in both pt-pt and en-pt"));
    }

    assert!(
        erros.is_empty(),
        "{} problems in the suite:\n{}",
        erros.len(),
        erros.join("\n")
    );
}

/// D5.3-2 (no weights): the issue-56 queries are the 4 texts of the issue, with fixed qids.
#[test]
fn d5_3_2_issue56_texts() {
    let mut obtidas: Vec<_> = load_queries()
        .into_iter()
        .filter(|q| q.origem.as_deref() == Some("issue-56"))
        .map(|q| (q.qid, q.fatia, q.texto))
        .collect();
    obtidas.sort();
    let esperadas = [
        ("q001", "pt-pt", "licença com assinatura pós-quântica"),
        ("q041", "en-pt", "disk full on the laptop because of tmp"),
        (
            "q042",
            "en-pt",
            "which harness to use for the external developer",
        ),
        ("q043", "en-pt", "never open a draft pull request"),
    ]
    .map(|(qid, fatia, texto)| (qid.to_string(), fatia.to_string(), texto.to_string()));
    assert_eq!(obtidas, esperadas, "issue-56 queries differ from the issue");
}

/// Function words of `docs/desenho/M5.3.md`. The list is closed: it does not grow.
const FUNCIONAIS: [&str; 28] = [
    "quais", "quando", "quanto", "quantos", "quantas", "porque", "sobre", "entre", "depois",
    "antes", "devem", "podem", "fazer", "minha", "nosso", "which", "where", "there", "their",
    "these", "those", "about", "after", "before", "should", "could", "would", "while",
];

/// Content words of a text, each reduced to its first 5 letters, lowercase and unaccented.
fn palavras_de_conteudo(texto: &str) -> HashSet<String> {
    let sem_acento: String = texto
        .to_lowercase()
        .chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            _ => c,
        })
        .collect();
    sem_acento
        .split(|c: char| !c.is_alphabetic())
        .filter(|p| p.chars().count() >= 5 && !FUNCIONAIS.contains(p))
        .map(|p| p.chars().take(5).collect())
        .collect()
}

/// D5.3-3 (no weights): in at least half of the queries of each slice, no content word of the
/// query appears in any of its relevantes.
#[test]
fn d5_3_3_paraphrase() {
    // The word rule itself
    assert_eq!(
        palavras_de_conteudo("Quais snapshots? Snapshot pós-quântica, QUANTOS e disco"),
        HashSet::from(["snaps", "quant", "disco"].map(String::from))
    );
    assert!(palavras_de_conteudo("which disk, sobre tmp").is_empty());

    let excerpts: HashMap<String, String> = load_corpus()
        .into_iter()
        .map(|c| (c.id, c.excerpt))
        .collect();
    let queries = load_queries();
    let mut erros: Vec<String> = Vec::new();
    for fatia in ["pt-pt", "en-pt", "en-en"] {
        let da_fatia: Vec<_> = queries.iter().filter(|q| q.fatia == fatia).collect();
        let mut repetem: Vec<String> = Vec::new();
        for q in &da_fatia {
            let da_consulta = palavras_de_conteudo(&q.texto);
            let mut comuns: Vec<String> = q
                .relevantes
                .iter()
                .filter_map(|id| excerpts.get(id))
                .flat_map(|e| palavras_de_conteudo(e))
                .filter(|p| da_consulta.contains(p))
                .collect();
            if !comuns.is_empty() {
                comuns.sort();
                comuns.dedup();
                repetem.push(format!("{} {comuns:?}", q.qid));
            }
        }
        let parafrases = da_fatia.len() - repetem.len();
        if parafrases * 2 < da_fatia.len() {
            erros.push(format!(
                "{fatia}: {parafrases} of {} queries are paraphrases, expected at least half; \
                 these repeat words of the target: {}",
                da_fatia.len(),
                repetem.join(", ")
            ));
        }
    }
    assert!(erros.is_empty(), "{}", erros.join("\n"));
}

/// What looks like private data in a text: e-mail, IP address or a path under /home.
fn dado_privado(texto: &str) -> Option<&'static str> {
    if texto.contains("/home") {
        return Some("/home path");
    }
    let email = texto.split_whitespace().any(|p| {
        p.split_once('@').is_some_and(|(local, dominio)| {
            local.ends_with(|c: char| c.is_alphanumeric())
                && dominio
                    .split_once('.')
                    .is_some_and(|(d, tld)| !d.is_empty() && tld.starts_with(char::is_alphabetic))
        })
    });
    if email {
        return Some("e-mail");
    }
    let ipv4 = texto
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .any(|p| p.trim_matches('.').parse::<std::net::Ipv4Addr>().is_ok());
    let ipv6 = texto
        .split(|c: char| !c.is_alphanumeric() && c != ':')
        .any(|p| p.parse::<std::net::Ipv6Addr>().is_ok());
    (ipv4 || ipv6).then_some("IP address")
}

/// D5.3-4 (no weights): no record or query has an e-mail, an IP address or a /home path.
#[test]
fn d5_3_4_no_private_data() {
    // The detector itself
    for (texto, esperado) in [
        ("fale com ana@example.com.", Some("e-mail")),
        ("o host 192.0.2.10:8080 caiu", Some("IP address")),
        ("rota para 198.51.100.0/24.", Some("IP address")),
        ("escuta em [2001:db8::1]", Some("IP address")),
        ("fica em /home/ana/notas", Some("/home path")),
        ("subvolume @home, kernel 6.8.1, std::env às 10:30", None),
    ] {
        assert_eq!(dado_privado(texto), esperado, "{texto}");
    }

    let corpus = load_corpus().into_iter().map(|c| (c.id, c.excerpt));
    let queries = load_queries().into_iter().map(|q| (q.qid, q.texto));
    let achados: Vec<_> = corpus
        .chain(queries)
        .filter_map(|(id, texto)| dado_privado(&texto).map(|tipo| (id, tipo)))
        .collect();
    assert!(achados.is_empty(), "private data in: {achados:?}");
}

/// Synthetic metrics for D5.3-5 and D5.3-8, with the issue-56 queries at rank 1.
fn metricas(pt_pt: f64, en_pt: f64, en_en: f64, recall5_en_en: f64) -> ModelMetrics {
    let fatia = |mrr_at_10, recall_at_5| SliceMetrics {
        n: 40,
        recall_at_1: 0.1,
        recall_at_5,
        mrr_at_10,
    };
    ModelMetrics {
        pt_pt: fatia(pt_pt, 0.5),
        en_pt: fatia(en_pt, 0.5),
        en_en: fatia(en_en, recall5_en_en),
        issue56_rank: issue56_no_topo(),
    }
}

/// D5.3-5 (selection rule, no weights): on top of the D5.1-3 cases, then:
/// - a candidate exactly at every limit is eligible, despite floating point rounding
/// - a candidate just below any limit is not
/// - with any registry model not measured, None
#[test]
fn d5_3_5_exact_gain_and_missing_model() {
    const E5_ID: &str = "candle-multilingual-e5-small";
    let com_e5 = |e5: ModelMetrics| {
        let mut modelos = HashMap::from([
            (L6_ID.to_string(), metricas(0.2, 0.2, 0.2, 0.2)),
            (E5_ID.to_string(), e5),
        ]);
        completar_registro(&mut modelos, L6_ID);
        Resultados {
            baseline: L6_ID.to_string(),
            modelos,
            ..Default::default()
        }
    };

    // Each limit alone: in f64, 0.3 < 0.2 + 0.10, 0.15 < 0.2 - 0.05 and 0.175 < 0.2 - 1/40
    for (caso, e5) in [
        ("pt-pt +0.10", metricas(0.3, 0.5, 0.2, 0.2)),
        ("en-pt +0.10", metricas(0.5, 0.3, 0.2, 0.2)),
        ("en-en -0.05", metricas(0.5, 0.5, 0.15, 0.2)),
        ("en-en recall@5 -1/40", metricas(0.5, 0.5, 0.2, 0.175)),
    ] {
        assert_eq!(
            escolher(&com_e5(e5)).as_deref(),
            Some(E5_ID),
            "exact limit should be eligible: {caso}"
        );
    }
    for (caso, e5) in [
        ("pt-pt", metricas(0.299, 0.5, 0.2, 0.2)),
        ("en-pt", metricas(0.5, 0.299, 0.2, 0.2)),
        ("en-en", metricas(0.5, 0.5, 0.149, 0.2)),
        ("en-en recall@5", metricas(0.5, 0.5, 0.2, 0.174)),
    ] {
        assert_eq!(
            escolher(&com_e5(e5)),
            None,
            "below the limit should not be eligible: {caso}"
        );
    }

    // e5 would win, but one registry model was not measured
    let completo = com_e5(metricas(0.5, 0.5, 0.2, 0.2));
    assert_eq!(escolher(&completo).as_deref(), Some(E5_ID));
    for m in latent_lynx::embed::KNOWN_MODELS {
        let mut parcial = completo.clone();
        parcial.modelos.remove(m.id);
        assert_eq!(escolher(&parcial), None, "{} was not measured", m.id);
    }
}

/// D5.3-6 (no weights): resultados.json is from suite v2, with n = 40 in every slice.
#[test]
fn d5_3_6_resultados_v2() {
    let resultados = load_resultados();
    assert_eq!(resultados.suite_version, 2, "suite_version");
    for (id, m) in &resultados.modelos {
        assert_eq!(
            [m.pt_pt.n, m.en_pt.n, m.en_en.n],
            [40; 3],
            "{id}: n per slice (pt-pt, en-pt, en-en)"
        );
    }
}

/// D5.3-8 (no weights): the report has only the models measured in the run, suite_version 2
/// and the sha256 of the current files.
#[test]
fn d5_3_8_report_only_has_measured_models() {
    let medidos = HashMap::from([(L6_ID.to_string(), metricas(0.2, 0.2, 0.2, 0.2))]);
    let relatorio = montar_relatorio(medidos.clone());
    assert_eq!(relatorio.modelos, medidos, "models not measured in the run");
    assert_eq!(relatorio.suite_version, 2);
    assert_eq!(relatorio.baseline, L6_ID);
    assert_eq!(relatorio.escolhido, None);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/retrieval");
    assert_eq!(
        relatorio.corpus_sha256,
        sha256_file(&dir.join("corpus.jsonl"))
    );
    assert_eq!(
        relatorio.queries_sha256,
        sha256_file(&dir.join("queries.jsonl"))
    );
}

/// D5.3-8 (no weights): better and worse queries are counted per slice, ties in neither.
#[test]
fn d5_3_8_better_and_worse_counts() {
    let queries: Vec<QueryRecord> = [
        ("a", "pt-pt"),
        ("b", "pt-pt"),
        ("c", "pt-pt"),
        ("d", "en-pt"),
        ("e", "en-en"),
    ]
    .map(|(qid, fatia)| QueryRecord {
        qid: qid.to_string(),
        fatia: fatia.to_string(),
        texto: String::new(),
        relevantes: vec!["r".to_string()],
        vizinhos: Vec::new(),
        origem: None,
    })
    .to_vec();
    let rankings = |r: [&[&str]; 5]| -> HashMap<String, Vec<String>> {
        queries
            .iter()
            .zip(r)
            .map(|(q, ids)| (q.qid.clone(), ids.iter().map(|s| s.to_string()).collect()))
            .collect()
    };
    let base = rankings([&["x", "r"], &["x", "r"], &["r"], &["r"], &["x"]]);
    let candidato = rankings([&["r"], &["r"], &["x", "r"], &["x"], &["x"]]);
    assert_eq!(
        melhoraram_pioraram(&queries, &base, &candidato),
        [("pt-pt", 2, 1), ("en-pt", 0, 1), ("en-en", 0, 0)]
    );
}
