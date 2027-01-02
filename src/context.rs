//! `lynx_context_hits` 2.0.0 envelope (ADR-0013, `docs/desenho/M6.1.md`). Does not open the store.

use crate::budget;
use crate::store::{Filters, IndexManifest, ScopedRow};
use serde::Serialize;
use sha2::{Digest, Sha256};

pub const CONTEXT_CONTRACT_VERSION: &str = "2.0.0";
pub const CONTEXT_KIND: &str = "lynx_context_hits";

#[derive(Debug, Serialize)]
pub struct ContextResponse {
    contract_version: &'static str,
    kind: &'static str,
    index: IndexOut,
    filters: Filters,
    top_k: usize,
    budget: Option<BudgetOut>,
    selection: SelectionOut,
    hits: Vec<HitOut>,
    rejected: Vec<RejectedOut>,
}

#[derive(Debug, Serialize)]
struct IndexOut {
    namespace: Option<String>,
    embed_model: String,
    embed_weights_sha256: Option<String>,
    chunk_strategy: String,
    source_fingerprint: String,
    built_at_utc: String,
}

#[derive(Debug, Serialize)]
struct BudgetOut {
    limit: u64,
    used: u64,
    unit: &'static str,
    count_method: &'static str,
    profile: Option<String>,
    profile_sha256: Option<String>,
}

#[derive(Debug, Serialize)]
struct SelectionOut {
    strategy: &'static str,
    truncation: &'static str,
    considered: usize,
    selected: usize,
}

#[derive(Debug, Serialize)]
struct LocatorOut {
    path: String,
    chunk_index: i32,
}

#[derive(Debug, Serialize)]
struct HitOut {
    rank: usize,
    id: String,
    locator: LocatorOut,
    corpus: Option<String>,
    source: Option<String>,
    source_hash: Option<String>,
    excerpt: String,
    excerpt_sha256: String,
    score: f64,
    distance: f64,
    cost: Option<u64>,
}

#[derive(Debug, Serialize)]
struct RejectedOut {
    rank: usize,
    id: String,
    cost: u64,
    reason: &'static str,
}

/// Builds the envelope from rows already in rank order. `limit` is the budget in `utf8-bytes`.
pub fn build(
    manifest: IndexManifest,
    filters: Filters,
    top_k: usize,
    limit: Option<u64>,
    rows: Vec<ScopedRow>,
) -> ContextResponse {
    let considered = rows.len();
    let costs: Vec<u64> = rows.iter().map(|r| r.excerpt.len() as u64).collect();
    let picked = limit.map(|limit| budget::select(&costs, limit));

    let mut hits = Vec::new();
    let mut rejected = Vec::new();
    for (i, (row, cost)) in rows.into_iter().zip(costs).enumerate() {
        let rank = i + 1;
        if picked.as_ref().is_some_and(|p| !p.selected[i]) {
            rejected.push(RejectedOut {
                rank,
                id: row.path,
                cost,
                reason: "over_budget",
            });
            continue;
        }
        hits.push(HitOut {
            rank,
            id: row.path.clone(),
            locator: LocatorOut {
                path: row.path,
                chunk_index: row.chunk_index,
            },
            corpus: row.corpus,
            source: row.source,
            source_hash: row.source_hash,
            excerpt_sha256: hex::encode(Sha256::digest(row.excerpt.as_bytes())),
            excerpt: row.excerpt,
            score: 1.0 / (1.0 + row.distance),
            distance: row.distance,
            cost: limit.map(|_| cost),
        });
    }

    ContextResponse {
        contract_version: CONTEXT_CONTRACT_VERSION,
        kind: CONTEXT_KIND,
        index: IndexOut {
            namespace: manifest.namespace,
            embed_model: manifest.embed_model,
            embed_weights_sha256: manifest.embed_weights_sha256,
            chunk_strategy: manifest.chunk_strategy,
            source_fingerprint: manifest.source_fingerprint,
            built_at_utc: manifest.built_at_utc,
        },
        filters,
        top_k,
        budget: limit.zip(picked).map(|(limit, p)| BudgetOut {
            limit,
            used: p.used,
            unit: "utf8-bytes",
            count_method: "exact",
            profile: None,
            profile_sha256: None,
        }),
        selection: SelectionOut {
            strategy: if limit.is_some() {
                "rank-greedy-v1"
            } else {
                "all"
            },
            truncation: "none",
            considered,
            selected: hits.len(),
        },
        hits,
        rejected,
    }
}
