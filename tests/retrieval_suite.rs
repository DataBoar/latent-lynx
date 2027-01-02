//! Retrieval suite with weights (D5.1-4, D5.3-7 and D5.3-8) and model registry/loading with weights (D5.1-6 to D5.1-8, D5.1-11, D5.1-12).
//!
//! Requires `--features candle` and model directories via `LYNX_RETRIEVAL_MODEL_DIRS`
//! (colon-separated) or `LYNX_MODEL_DIR` / `LYNX_MODEL_DIR_ALT`. Without model dirs, prints
//! skip message and returns. With `LYNX_RETRIEVAL_REPORT=<file>`, writes measured resultados.json
//! (only the models of this run, both sha256) and does not compare against existing file.
//! With the L6 and another model in the same run, prints per slice how many queries got better
//! and worse than the L6.

mod retrieval_comum;
use latent_lynx::embed::{known_model_by_safetensors_sha256, make_embedder, Embedder};
use retrieval_comum::{
    compute_all_metrics, load_corpus, load_queries, load_resultados, melhoraram_pioraram,
    montar_relatorio, no_top_3, run_executor, sha256_file, FOLGA, L6_ID,
};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

#[test]
fn retrieval_suite_reproduces_recorded_numbers() {
    let model_dirs = std::env::var("LYNX_RETRIEVAL_MODEL_DIRS")
        .or_else(|_| std::env::var("LYNX_MODEL_DIR"))
        .ok();

    let Some(dirs_str) = model_dirs else {
        eprintln!("skip retrieval_suite: no model dir — NOT verified");
        return;
    };

    let dirs: Vec<_> = dirs_str.split(':').map(Path::new).collect();
    let corpus = load_corpus();
    let queries = load_queries();
    let resultados = load_resultados();

    let report_path = std::env::var("LYNX_RETRIEVAL_REPORT").ok();

    // Collect all metrics first
    let mut all_metrics = std::collections::HashMap::new();
    let mut all_rankings = std::collections::BTreeMap::new();

    for dir in &dirs {
        // Identify model by embedder.name() (registry will be implemented in D5.1-6)
        let embedder = make_embedder("candle", Some(dir))
            .unwrap_or_else(|e| panic!("make_embedder for {}: {e}", dir.display()));
        let model_name = embedder.name().to_string();

        let rankings = run_executor(dir, &queries, &corpus);
        let metrics = compute_all_metrics(&queries, &rankings);

        all_metrics.insert(model_name.clone(), metrics.clone());
        all_rankings.insert(model_name, rankings);

        if report_path.is_none() {
            // Verify mode: compare against recorded numbers immediately
            let model_name = embedder.name();
            if !resultados.modelos.contains_key(model_name) {
                panic!(
                    "no recorded results for {} (dir: {})",
                    model_name,
                    dir.display()
                );
            }

            let recorded = &resultados.modelos[model_name];

            assert_eq!(
                [metrics.pt_pt.n, metrics.en_pt.n, metrics.en_en.n],
                [recorded.pt_pt.n, recorded.en_pt.n, recorded.en_en.n],
                "{}: queries per slice differ from recorded",
                model_name
            );

            // Each metric within 1/n (one query) of recorded value
            let tolerance_pt = 1.0 / recorded.pt_pt.n as f64 + FOLGA;
            let tolerance_en_pt = 1.0 / recorded.en_pt.n as f64 + FOLGA;
            let tolerance_en_en = 1.0 / recorded.en_en.n as f64 + FOLGA;

            assert!(
                (metrics.pt_pt.recall_at_1 - recorded.pt_pt.recall_at_1).abs() <= tolerance_pt,
                "{}: pt-pt recall@1 diff > 1/n",
                model_name
            );
            assert!(
                (metrics.pt_pt.recall_at_5 - recorded.pt_pt.recall_at_5).abs() <= tolerance_pt,
                "{}: pt-pt recall@5 diff > 1/n",
                model_name
            );
            assert!(
                (metrics.pt_pt.mrr_at_10 - recorded.pt_pt.mrr_at_10).abs() <= tolerance_pt,
                "{}: pt-pt mrr@10 diff > 1/n",
                model_name
            );

            assert!(
                (metrics.en_pt.recall_at_1 - recorded.en_pt.recall_at_1).abs() <= tolerance_en_pt,
                "{}: en-pt recall@1 diff > 1/n",
                model_name
            );
            assert!(
                (metrics.en_pt.recall_at_5 - recorded.en_pt.recall_at_5).abs() <= tolerance_en_pt,
                "{}: en-pt recall@5 diff > 1/n",
                model_name
            );
            assert!(
                (metrics.en_pt.mrr_at_10 - recorded.en_pt.mrr_at_10).abs() <= tolerance_en_pt,
                "{}: en-pt mrr@10 diff > 1/n",
                model_name
            );

            assert!(
                (metrics.en_en.recall_at_1 - recorded.en_en.recall_at_1).abs() <= tolerance_en_en,
                "{}: en-en recall@1 diff > 1/n",
                model_name
            );
            assert!(
                (metrics.en_en.recall_at_5 - recorded.en_en.recall_at_5).abs() <= tolerance_en_en,
                "{}: en-en recall@5 diff > 1/n",
                model_name
            );
            assert!(
                (metrics.en_en.mrr_at_10 - recorded.en_en.mrr_at_10).abs() <= tolerance_en_en,
                "{}: en-en mrr@10 diff > 1/n",
                model_name
            );

            // Issue-56 condition (top 3) matches recorded
            for (qid, recorded_rank) in &recorded.issue56_rank {
                let measured_rank = metrics.issue56_rank.get(qid).cloned().flatten();
                assert_eq!(
                    no_top_3(measured_rank),
                    no_top_3(*recorded_rank),
                    "{}: issue-56 top 3 for {} differs: recorded {:?} vs measured {:?}",
                    model_name,
                    qid,
                    recorded_rank,
                    measured_rank
                );
            }
        }
    }

    // Aggregates only: nothing per query
    for (model_name, rankings) in all_rankings.iter().filter(|(id, _)| *id != L6_ID) {
        let Some(l6) = all_rankings.get(L6_ID) else {
            eprintln!("{model_name}: L6 not in this run, better/worse NOT counted");
            continue;
        };
        for (fatia, melhor, pior) in melhoraram_pioraram(&queries, l6, rankings) {
            eprintln!("{model_name} vs L6, {fatia}: {melhor} better, {pior} worse");
        }
    }

    // Write report once after all models are measured
    if let Some(ref report_path) = report_path {
        let relatorio = montar_relatorio(all_metrics);
        let json = serde_json::to_string_pretty(&relatorio).expect("serialize resultados");
        std::fs::write(report_path, json).expect("write report");
        eprintln!("retrieval_suite report written to {}", report_path);
    }
}

// ========================================================================
// D5.1-6 a D5.1-8, D5.1-11 e D5.1-12: registro e carga com pesos (feature `candle`)
// ========================================================================

/// Id e sha256 do `model.safetensors` de cada modelo do registro, conferidos à mão.
/// Referência independente do `KNOWN_MODELS`: o D5.1-6 cruza os dois.
const REFERENCIA: [(&str, &str); 3] = [
    (
        "candle-minilm-l6-v2",
        "53aa51172d142c89d9012cce15ae4d6cc0ca6895895114379cacb4fab128d9db",
    ),
    (
        "candle-paraphrase-multilingual-minilm-l12-v2",
        "eaa086f0ffee582aeb45b36e34cdd1fe2d6de2bef61f8a559a1bbc9bd955917b",
    ),
    (
        "candle-multilingual-e5-small",
        "1a55775f53449dac10a2bcbc312469fac40b96d53198c407081a831f81c98477",
    ),
];
const E5_ID: &str = "candle-multilingual-e5-small";

/// Bundles pelo ambiente: `LYNX_MODEL_DIR`, `LYNX_MODEL_DIR_ALT` e `LYNX_RETRIEVAL_MODEL_DIRS`.
/// Devolve `None` quando nenhuma está definida (o teste imprime `NOT verified` e volta).
fn bundle_dirs_do_ambiente() -> Option<Vec<PathBuf>> {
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
    if dirs.is_empty() {
        None
    } else {
        Some(dirs)
    }
}

/// Id e sha256 de referência do bundle, pelo sha256 do `model.safetensors`.
/// Panica se o bundle não é de um modelo do registro.
fn referencia_do_bundle(dir: &Path) -> (&'static str, &'static str) {
    let sha = sha256_file(&dir.join("model.safetensors"));
    REFERENCIA
        .iter()
        .copied()
        .find(|(_, s)| *s == sha)
        .unwrap_or_else(|| panic!("{} is not a registry bundle (sha256 {sha})", dir.display()))
}

/// D5.1-6 (pesos): given the bundle of each model in the registry, when calling
/// `make_embedder("candle", dir)`, then `name() == id` and
/// `weights_sha256() == Some(safetensors_sha256)`.
#[test]
fn d5_1_6_registry_model_name_and_sha256() {
    let Some(dirs) = bundle_dirs_do_ambiente() else {
        eprintln!("skip d5_1_6: no model dir — NOT verified");
        return;
    };
    for dir in &dirs {
        let (id, sha) = referencia_do_bundle(dir);
        let embedder = make_embedder("candle", Some(dir.as_path()))
            .unwrap_or_else(|e| panic!("make_embedder for {}: {e}", dir.display()));
        assert_eq!(embedder.name(), id, "name mismatch for {}", dir.display());
        assert_eq!(
            embedder.weights_sha256(),
            Some(sha),
            "weights_sha256 mismatch for {}",
            dir.display()
        );
        assert_eq!(
            known_model_by_safetensors_sha256(sha).map(|m| m.id),
            Some(id),
            "KNOWN_MODELS row for {id} differs from the reference table"
        );
    }
}

/// D5.1-7 (feature `candle`, sem pesos): given a temp dir with arbitrary 16-byte
/// model.safetensors, tokenizer.json and config.json, loading fails with
/// "unknown model bundle: model.safetensors sha256=<sha>" and no new files are created.
#[test]
fn d5_1_7_unknown_model_bundle_fails_closed() {
    let dir = tempdir().expect("tempdir");
    fs::write(dir.path().join("model.safetensors"), b"0123456789abcdef").expect("write model");
    fs::write(dir.path().join("tokenizer.json"), b"{}").expect("write tokenizer");
    fs::write(dir.path().join("config.json"), b"{}").expect("write config");

    let sha = hex::encode(Sha256::digest(b"0123456789abcdef"));
    let expected_err = format!("unknown model bundle: model.safetensors sha256={sha}");

    let err = match make_embedder("candle", Some(dir.path())) {
        Ok(_) => panic!("expected error"),
        Err(e) => e,
    };
    assert!(
        err.contains(&expected_err),
        "expected error '{expected_err}', got '{err}'"
    );

    let entries: Vec<_> = fs::read_dir(dir.path())
        .expect("read dir")
        .flatten()
        .collect();
    assert_eq!(entries.len(), 3, "directory should still have only 3 files");
}

/// D5.1-8 (pesos): given a temp dir with a symlink to the L6 model.safetensors, the real
/// config.json and a tokenizer.json with one byte flipped, loading fails with
/// "sha256 mismatch for" and the tokenizer.json path. Same for a flipped config.json.
#[test]
fn d5_1_8_tokenizer_config_sha256_mismatch() {
    let Some(dirs) = bundle_dirs_do_ambiente() else {
        eprintln!("skip d5_1_8: no model dir — NOT verified");
        return;
    };
    let Some(l6) = dirs.iter().find(|d| referencia_do_bundle(d).0 == L6_ID) else {
        eprintln!("skip d5_1_8: no L6 bundle in model dirs — NOT verified");
        return;
    };
    let l6_model = l6.join("model.safetensors");
    let l6_config = l6.join("config.json");
    let l6_tokenizer = l6.join("tokenizer.json");

    // tokenizer.json alterado
    let dir = tempdir().expect("tempdir");
    std::os::unix::fs::symlink(&l6_model, dir.path().join("model.safetensors"))
        .expect("symlink model");
    fs::copy(&l6_config, dir.path().join("config.json")).expect("copy config");
    let mut tokenizer_bytes = fs::read(&l6_tokenizer).expect("read tokenizer");
    tokenizer_bytes[0] ^= 0xFF;
    fs::write(dir.path().join("tokenizer.json"), &tokenizer_bytes).expect("write tokenizer");

    let err = match make_embedder("candle", Some(dir.path())) {
        Ok(_) => panic!("expected error"),
        Err(e) => e,
    };
    assert!(
        err.contains("sha256 mismatch for") && err.contains("tokenizer.json"),
        "expected tokenizer sha256 mismatch, got: {err}"
    );

    // config.json alterado
    let dir = tempdir().expect("tempdir");
    std::os::unix::fs::symlink(&l6_model, dir.path().join("model.safetensors"))
        .expect("symlink model");
    fs::copy(&l6_tokenizer, dir.path().join("tokenizer.json")).expect("copy tokenizer");
    let mut config_bytes = fs::read(&l6_config).expect("read config");
    config_bytes[0] ^= 0xFF;
    fs::write(dir.path().join("config.json"), &config_bytes).expect("write config");

    let err = match make_embedder("candle", Some(dir.path())) {
        Ok(_) => panic!("expected error"),
        Err(e) => e,
    };
    assert!(
        err.contains("sha256 mismatch for") && err.contains("config.json"),
        "expected config sha256 mismatch, got: {err}"
    );
}

/// D5.1-11 (pesos): for each model, a 700-word text produces Ok with 384 dimensions (truncation).
#[test]
fn d5_1_11_truncation_700_words() {
    let Some(dirs) = bundle_dirs_do_ambiente() else {
        eprintln!("skip d5_1_11: no model dir — NOT verified");
        return;
    };
    let long_text = "word ".repeat(700);
    for dir in &dirs {
        let (id, _) = referencia_do_bundle(dir);
        let embedder = make_embedder("candle", Some(dir.as_path()))
            .unwrap_or_else(|e| panic!("make_embedder for {}: {e}", dir.display()));
        assert_eq!(embedder.name(), id);
        let vec = embedder
            .embed(&long_text)
            .unwrap_or_else(|e| panic!("embed 700 words for {}: {e}", dir.display()));
        assert_eq!(vec.len(), 384, "embedding dim should be 384 for {id}");
    }
}

/// D5.1-12 (pesos): for e5, `embed_query(t) != embed(t)`; for L6 and L12 they are equal.
#[test]
fn d5_1_12_embed_query_vs_embed() {
    let Some(dirs) = bundle_dirs_do_ambiente() else {
        eprintln!("skip d5_1_12: no model dir — NOT verified");
        return;
    };
    let test_text = "hello world test query";
    let mut viu_e5 = false;
    for dir in &dirs {
        let (id, _) = referencia_do_bundle(dir);
        let embedder = make_embedder("candle", Some(dir.as_path()))
            .unwrap_or_else(|e| panic!("make_embedder for {}: {e}", dir.display()));
        let doc = Embedder::embed(&*embedder, test_text).expect("embed");
        let query = Embedder::embed_query(&*embedder, test_text).expect("embed_query");
        if id == E5_ID {
            viu_e5 = true;
            assert_ne!(
                doc, query,
                "e5 embed_query should differ from embed (prefixes)"
            );
        } else {
            assert_eq!(doc, query, "{id} embed_query should equal embed");
        }
    }
    if !viu_e5 {
        eprintln!("d5_1_12: no e5 bundle in model dirs — e5 branch NOT verified");
    }
}
