//! Contratos de saída (M6.1, docs/desenho/M6.1.md): o `1.0.0` real e os exemplos do `2.0.0`.

use serde::{Deserialize, Deserializer};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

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
    #[serde(rename = "filters")]
    _filters: Filters,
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
    #[serde(rename = "corpus", deserialize_with = "presente")]
    _corpus: Option<String>,
    #[serde(rename = "source", deserialize_with = "presente")]
    _source: Option<String>,
    #[serde(rename = "path_prefix", deserialize_with = "presente")]
    _path_prefix: Option<String>,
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
    #[serde(rename = "corpus", deserialize_with = "presente")]
    _corpus: Option<String>,
    #[serde(rename = "source", deserialize_with = "presente")]
    _source: Option<String>,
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
fn valida(texto: &str) -> Result<(), String> {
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
    exige(custos.iter().sum::<u64>() == b.used, "soma-errada")?;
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

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/contrato_contexto")
}

/// `(nome sem extensão, conteúdo)` de cada exemplo da pasta.
fn exemplos(pasta: &str) -> Vec<(String, String)> {
    let mut v: Vec<_> = std::fs::read_dir(fixtures().join(pasta))
        .expect("pasta de exemplos")
        .map(|f| {
            let p = f.expect("entrada").path();
            let nome = p.file_stem().expect("nome").to_string_lossy().into_owned();
            (nome, std::fs::read_to_string(&p).expect("ler exemplo"))
        })
        .collect();
    v.sort();
    assert!(!v.is_empty(), "nenhum exemplo em {pasta}");
    v
}

#[test]
fn d6_1_1_saida_real_igual_a_fixture_1_0_0() {
    let dir = tempfile::tempdir().expect("tempdir");
    let lynx = |args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_latent-lynx"));
        c.args(["--embedder", "mock", "--db"])
            .arg(dir.path().join("lynx.db"))
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        c
    };
    let mut index = lynx(&[]).spawn().expect("indexar");
    index
        .stdin
        .take()
        .expect("stdin")
        .write_all("{\"path\":\"a.txt\",\"excerpt\":\"olá, lince\"}\n".as_bytes())
        .expect("escrever");
    assert!(index.wait().expect("esperar").success());

    let out = lynx(&["--query", "olá, lince"])
        .output()
        .expect("consultar");
    assert_eq!(out.status.code(), Some(0));
    let fixture = std::fs::read_to_string(fixtures().join("query-1.0.0.json")).expect("fixture");
    assert_eq!(String::from_utf8_lossy(&out.stdout), fixture);
}

#[test]
fn d6_1_2_exemplos_validos_passam() {
    for (nome, texto) in exemplos("validos") {
        assert_eq!(valida(&texto), Ok(()), "{nome}");
    }
}

#[test]
fn d6_1_3_exemplos_invalidos_sao_recusados_pelo_motivo_do_nome() {
    for (nome, texto) in exemplos("invalidos") {
        let erro = valida(&texto).expect_err(&nome);
        assert!(erro.starts_with(&nome), "{nome}: recusado por '{erro}'");
    }
}
