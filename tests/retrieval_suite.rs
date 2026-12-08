//! Retrieval suite with weights (D5.1-4).
//!
//! Requires `--features candle` and model directories via `LYNX_RETRIEVAL_MODEL_DIRS`
//! (colon-separated) or `LYNX_MODEL_DIR`. Without model dirs, prints skip message
//! and returns. With `LYNX_RETRIEVAL_REPORT=<file>`, writes measured resultados.json.

mod retrieval_comum;
use retrieval_comum::{
    compute_all_metrics, load_corpus, load_queries, load_resultados, run_executor,
};
use std::path::Path;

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

    for dir in &dirs {
        let model_name = dir.file_name().unwrap().to_string_lossy().to_string();
        // Identify model by registry (will be implemented in D5.1-6)
        // For now, skip if not in resultados
        if !resultados.modelos.contains_key(&model_name) {
            panic!("no recorded results for {}", model_name);
        }

        let rankings = run_executor(dir, &queries, &corpus);
        let metrics = compute_all_metrics(&queries, &rankings);

        let recorded = &resultados.modelos[&model_name];

        // Each metric within 1/n of recorded value
        let tolerance_pt = 1.0 / recorded.pt_pt.n as f64;
        let tolerance_en_pt = 1.0 / recorded.en_pt.n as f64;
        let tolerance_en_en = 1.0 / recorded.en_en.n as f64;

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
                measured_rank, *recorded_rank,
                "{}: issue56_rank for {} differs: recorded {:?} vs measured {:?}",
                model_name, qid, recorded_rank, measured_rank
            );
        }
    }

    // Write report if requested
    if let Ok(report_path) = std::env::var("LYNX_RETRIEVAL_REPORT") {
        let mut updated = resultados.clone();
        for dir in &dirs {
            let model_name = dir.file_name().unwrap().to_string_lossy().to_string();
            let rankings = run_executor(dir, &queries, &corpus);
            let metrics = compute_all_metrics(&queries, &rankings);
            updated.modelos.insert(model_name, metrics);
        }
        // Recompute escolhido
        updated.escolhido = retrieval_comum::escolher(&updated);
        let json = serde_json::to_string_pretty(&updated).expect("serialize resultados");
        std::fs::write(&report_path, json).expect("write report");
        eprintln!("retrieval_suite report written to {}", report_path);
    }
}
