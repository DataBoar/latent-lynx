//! Guarda de presença do escopo v0.1 no README.md (D1.1-1..4).
//! Confere que o README tem a seção "Escopo da v0.1" com a frase do escopo honesto
//! e as 4 ressalvas, a linha do binário publicado e não diz que o binário é só mock.

#[test]
fn d1_1_1_readme_has_scope_section() {
    let readme = include_str!("../README.md");
    assert!(
        readme.contains("## Escopo da v0.1"),
        "README deve ter seção '## Escopo da v0.1'"
    );

    // Frase do escopo honesto
    assert!(
        readme.contains("embeda e recupera localmente, offline, com pesos pinados e verificados; retrieve-only (não gera texto, não é LLM, não é agente)"),
        "README deve ter a frase do escopo honesto"
    );

    // Ressalva 1: embedder padrão candle, mock só com --embedder mock, falha fechado
    exige(
        ressalva(readme, 1),
        &[
            "usa `CandleEmbedder` por padrão",
            "**não semântico**",
            "só roda com `--embedder mock` explícito",
            "Sem a feature `candle` ou sem `--model-dir`, a CLI falha fechado",
        ],
    );

    // Ressalva 2: pesos fora do git, hash conferido
    exige(
        ressalva(readme, 2),
        &[
            "`.safetensors`",
            "não entram no repositório",
            "`--model-dir`",
            "o hash SHA-256 é conferido na carga",
        ],
    );

    // Ressalva 3: os números da paridade vêm das fixtures que o teste de paridade usa
    let (modelos, textos) = paridade_medida();
    exige(
        ressalva(readme, 3),
        &[
            &format!("{modelos} modelos do registro"),
            &format!("{textos} textos cada"),
            "`tests/minilm_parity.rs`",
            "Não é suíte de qualidade de retrieval",
        ],
    );

    // Ressalva 4: benchmark smoke de 3 textos, não carga
    exige(ressalva(readme, 4), &["*smoke* de 3 textos", "Não é carga"]);
}

/// Texto entre `inicio` e `fim` (ou o fim do documento, se `fim` não aparece).
fn trecho<'a>(doc: &'a str, inicio: &str, fim: &str) -> &'a str {
    let (_, resto) = doc
        .split_once(inicio)
        .unwrap_or_else(|| panic!("falta `{}`", inicio.trim()));
    resto.split_once(fim).map_or(resto, |(t, _)| t)
}

/// Parágrafo da ressalva `n` em `### Ressalvas`.
fn ressalva(readme: &str, n: usize) -> &str {
    let secao = trecho(readme, "\n### Ressalvas\n", "\n### ");
    trecho(secao, &format!("\n{n}. "), "\n\n")
}

fn exige(texto: &str, partes: &[&str]) {
    for parte in partes {
        assert!(texto.contains(parte), "falta `{parte}` em: {texto}");
    }
}

/// Quantos modelos têm referência de paridade e quantos textos cada um mede.
fn paridade_medida() -> (usize, usize) {
    let refs = [
        include_str!("fixtures/minilm_parity/parity_ref_candle-minilm-l6-v2.json"),
        include_str!("fixtures/minilm_parity/parity_ref_candle-multilingual-e5-small.json"),
        include_str!(
            "fixtures/minilm_parity/parity_ref_candle-paraphrase-multilingual-minilm-l12-v2.json"
        ),
    ];
    let textos: Vec<usize> = refs
        .iter()
        .map(|r| {
            let v: serde_json::Value = serde_json::from_str(r).expect("parity_ref é JSON");
            let casos = v["cases"].as_array().expect("`cases` é uma lista");
            let unicos: std::collections::HashSet<_> = casos
                .iter()
                .map(|c| c["text"].as_str().expect("`text`"))
                .collect();
            unicos.len()
        })
        .collect();
    assert!(
        textos.iter().all(|n| *n == textos[0]),
        "os modelos medem quantidades diferentes de textos: {textos:?}"
    );
    (refs.len(), textos[0])
}

#[test]
fn d1_1_2_readme_has_published_binary_line() {
    let readme = include_str!("../README.md");
    exige(
        trecho(readme, "\n### Binário da Release\n", "\n### "),
        &[
            "O binário da Release é compilado com `--features candle`",
            "busca semântica real com `--model-dir <dir>`",
            "Os pesos não vêm na Release nem são baixados",
        ],
    );
    // Nenhuma linha que fale do binário publicado deixa de dizer que ele tem o candle
    for linha in readme
        .lines()
        .filter(|l| l.contains("binário da Release") || l.contains("binário publicado"))
    {
        assert!(linha.contains("--features candle"), "sem candle: {linha}");
    }
}

#[test]
fn d1_1_3_changelog_datado_na_release() {
    let changelog = include_str!("../CHANGELOG.md");
    // 0.1.0 datada na Release (M1.3): check-tag.sh recusa a tag final sem AAAA-MM-DD
    assert!(
        changelog.contains("## [0.1.0] - 2026-12-08"),
        "CHANGELOG deve ter '## [0.1.0] - 2026-12-08'"
    );
    assert!(
        !changelog.contains("## [0.1.0] - 2026-10-03"),
        "CHANGELOG não deve ter data fixa na 0.1.0"
    );
}

#[test]
fn d1_1_4_changelog_known_limitations() {
    let changelog = include_str!("../CHANGELOG.md");
    // Seção Known limitations da 0.1.0
    let in_010 = trecho(changelog, "\n## [0.1.0]", "\n## [");
    let known_lims = trecho(in_010, "\n### Known limitations\n", "\n### ");

    // 4 ressalvas + linha do binário publicado
    exige(
        known_lims,
        &[
            "O embedder default é `candle`",
            "O `mock` só roda com `--embedder mock`, para testes",
            "Os pesos não vão no git",
            "medida em 1 canário",
            "Não é suíte de qualidade de retrieval",
            "Benchmark de CPU é smoke (3 textos), não carga",
            "O binário da Release é compilado com `--features candle`",
        ],
    );
}
