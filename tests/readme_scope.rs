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

    // Ressalva 1: embedder padrão candle, mock só com --embedder mock
    assert!(
        readme.contains("--embedder mock"),
        "README deve mencionar --embedder mock para testes"
    );
    assert!(
        readme.contains("padrão") && readme.contains("candle"),
        "README deve dizer que o padrão é candle"
    );

    // Ressalva 2: pesos fora do git / safetensors
    assert!(
        readme.contains("safetensors") || readme.contains(".safetensors"),
        "README deve mencionar safetensors"
    );

    // Ressalva 3: paridade 1 canário
    assert!(
        readme.contains("1 canário") || readme.contains("1.3e-7") || readme.contains("paridade"),
        "README deve mencionar paridade em 1 canário"
    );

    // Ressalva 4: benchmark smoke 3 textos
    assert!(
        readme.contains("3 textos") || readme.contains("smoke"),
        "README deve mencionar benchmark smoke de 3 textos"
    );
}

#[test]
fn d1_1_2_readme_has_published_binary_line() {
    let readme = include_str!("../README.md");
    // Linha do binário publicado cita --features candle e --model-dir
    assert!(
        readme.contains("--features candle") && readme.contains("--model-dir"),
        "README deve citar --features candle e --model-dir para o binário da Release"
    );
    // Não diz que o binário publicado é só mock
    assert!(
        !readme.contains("binário da Release") || readme.contains("--features candle"),
        "README não deve dizer que o binário da Release é só mock sem citar candle"
    );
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
    let in_010 = changelog.split("## [0.1.0]").nth(1).unwrap_or("");
    let known_lims = in_010
        .split("### Known limitations")
        .nth(1)
        .unwrap_or(in_010);

    // 4 ressalvas + linha do binário publicado
    assert!(
        known_lims.contains("--embedder mock"),
        "Known limitations deve mencionar --embedder mock"
    );
    assert!(
        known_lims.contains("safetensors") || known_lims.contains(".safetensors"),
        "Known limitations deve mencionar safetensors"
    );
    assert!(
        known_lims.contains("canário") || known_lims.contains("paridade"),
        "Known limitations deve mencionar paridade/canário"
    );
    assert!(
        known_lims.contains("smoke") || known_lims.contains("3 textos"),
        "Known limitations deve mencionar smoke/3 textos"
    );
    assert!(
        known_lims.contains("--features candle") && known_lims.contains("binário da Release"),
        "Known limitations deve ter a linha do binário publicado com --features candle"
    );
}
