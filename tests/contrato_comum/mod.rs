//! Validador do envelope `2.0.0` (docs/desenho/M6.1.md), usado nos exemplos e na saída real.

use serde::{Deserialize, Deserializer};
use sha2::{Digest, Sha256};

/// O campo tem de aparecer, mesmo nulo: sem isto, o serde aceita a ausência de um `Option`.
fn presente<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::deserialize(d)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    contract_version: String,
    kind: String,
    index: Index,
    filters: Filters,
    top_k: usize,
    #[serde(deserialize_with = "presente")]
    budget: Option<Budget>,
    selection: Selection,
    hits: Vec<Hit>,
    rejected: Vec<Rejected>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    namespace: String,
    embed_model: String,
    #[serde(deserialize_with = "presente")]
    embed_weights_sha256: Option<String>,
    chunk_strategy: String,
    source_fingerprint: String,
    built_at_utc: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Filters {
    #[serde(deserialize_with = "presente")]
    corpus: Option<String>,
    #[serde(deserialize_with = "presente")]
    source: Option<String>,
    #[serde(deserialize_with = "presente")]
    path_prefix: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Budget {
    limit: u64,
    used: u64,
    unit: String,
    count_method: String,
    #[serde(deserialize_with = "presente")]
    profile: Option<String>,
    #[serde(deserialize_with = "presente")]
    profile_sha256: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    strategy: String,
    truncation: String,
    considered: usize,
    selected: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Locator {
    path: String,
    chunk_index: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Hit {
    rank: usize,
    id: String,
    locator: Locator,
    #[serde(deserialize_with = "presente")]
    corpus: Option<String>,
    #[serde(deserialize_with = "presente")]
    source: Option<String>,
    #[serde(rename = "source_hash", deserialize_with = "presente")]
    _source_hash: Option<String>,
    excerpt: String,
    excerpt_sha256: String,
    score: f64,
    distance: f64,
    #[serde(deserialize_with = "presente")]
    cost: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rejected {
    rank: usize,
    #[serde(rename = "id")]
    _id: String,
    cost: u64,
    reason: String,
}

fn exige(ok: bool, motivo: &str) -> Result<(), String> {
    ok.then_some(()).ok_or_else(|| motivo.to_string())
}

fn hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// As regras do envelope `2.0.0`. O erro começa com o nome do exemplo inválido que o exercita.
pub fn valida(texto: &str) -> Result<(), String> {
    let e: Envelope = serde_json::from_str(texto).map_err(|err| {
        let err = err.to_string();
        let motivo = if err.starts_with("missing field") {
            "campo-faltando"
        } else if err.starts_with("unknown field") {
            "campo-a-mais"
        } else {
            "json"
        };
        format!("{motivo}: {err}")
    })?;
    exige(
        e.contract_version == "2.0.0" && e.kind == "lynx_context_hits",
        "versao-desconhecida",
    )?;
    exige(
        (1..=256).contains(&e.index.namespace.len())
            && !e.index.namespace.chars().any(char::is_control),
        "namespace-vazio",
    )?;
    exige(
        !e.index.embed_model.is_empty()
            && !e.index.chunk_strategy.is_empty()
            && !e.index.built_at_utc.is_empty()
            && hex64(&e.index.source_fingerprint)
            && e.index.embed_weights_sha256.as_deref().is_none_or(hex64),
        "index",
    )?;

    for h in &e.hits {
        exige(
            hex::encode(Sha256::digest(h.excerpt.as_bytes())) == h.excerpt_sha256,
            "trecho-alterado",
        )?;
        exige(h.id == h.locator.path, "id")?;
        let f = &e.filters;
        exige(
            f.corpus.is_none() || f.corpus == h.corpus,
            "corpus-fora-do-filtro",
        )?;
        exige(
            f.source.is_none() || f.source == h.source,
            "source-fora-do-filtro",
        )?;
        let prefixo = f.path_prefix.as_deref().unwrap_or("");
        exige(h.locator.path.starts_with(prefixo), "path-fora-do-filtro")?;
        exige((h.score - 1.0 / (1.0 + h.distance)).abs() < 1e-9, "score")?;
    }
    for par in e.hits.windows(2) {
        exige(par[0].rank < par[1].rank, "rank-fora-de-ordem")?;
        let chave = |h: &Hit| (h.locator.path.clone(), h.locator.chunk_index);
        exige(
            par[0].distance < par[1].distance
                || (par[0].distance == par[1].distance && chave(&par[0]) < chave(&par[1])),
            "empate-sem-desempate",
        )?;
    }

    let mut ranks: Vec<usize> = e.hits.iter().map(|h| h.rank).collect();
    ranks.extend(e.rejected.iter().map(|r| r.rank));
    ranks.sort_unstable();
    exige(
        e.selection.selected == e.hits.len()
            && e.selection.considered == ranks.len()
            && e.selection.considered <= e.top_k
            && ranks.iter().copied().eq(1..=ranks.len()),
        "contagem-errada",
    )?;
    exige(e.selection.truncation == "none", "truncation")?;

    let Some(b) = &e.budget else {
        return exige(
            e.selection.strategy == "all"
                && e.rejected.is_empty()
                && e.hits.iter().all(|h| h.cost.is_none()),
            "sem-orcamento",
        );
    };
    exige(e.selection.strategy == "rank-greedy-v1", "strategy")?;
    exige(
        match (b.unit.as_str(), b.count_method.as_str()) {
            ("utf8-bytes", "exact") => b.profile.is_none() && b.profile_sha256.is_none(),
            ("tokens", "exact") => {
                b.profile.is_some() && b.profile_sha256.as_deref().is_some_and(hex64)
            }
            ("tokens", "estimate") => b.profile.is_some() && b.profile_sha256.is_none(),
            _ => false,
        },
        "tokens-sem-perfil",
    )?;
    let custos: Option<Vec<u64>> = e.hits.iter().map(|h| h.cost).collect();
    let custos = custos.ok_or("cost")?;
    exige(
        b.unit != "utf8-bytes"
            || e.hits
                .iter()
                .all(|h| h.cost == Some(h.excerpt.len() as u64)),
        "cost",
    )?;
    let soma = custos.iter().try_fold(0u64, |s, c| s.checked_add(*c));
    exige(soma == Some(b.used), "soma-errada")?;
    exige(b.limit > 0 && b.used <= b.limit, "orcamento-estourado")?;
    // Guloso por rank: cada rejeitado não cabia no que restava quando chegou a vez dele.
    for r in &e.rejected {
        let antes = e.hits.iter().filter(|h| h.rank < r.rank);
        let usado: u64 = antes.filter_map(|h| h.cost).sum();
        exige(
            r.reason == "over_budget" && usado.saturating_add(r.cost) > b.limit,
            "rejeitado-que-cabia",
        )?;
    }
    Ok(())
}
