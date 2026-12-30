//! Aceitação da M1.1 (#33): o README e o CHANGELOG afirmam só o que o binário entrega.
//!
//! Caixa-preta pelo binário (`docs/desenho/M1.1.md`, A1.1-2 a A1.1-9): argumentos,
//! stdin, stdout, stderr e código de saída, com banco em diretório temporário, sem
//! rede e sem pesos. O comportamento já existe no `main`, então nenhum teste é
//! pendente (desenho, linha 73): uma falha aqui é achado contra o README ou o código.
//!
//! - Todo teste passa `--embedder mock` explícito, porque o padrão é o `candle` (M1.4).
//! - O A1.1-1 foi retirado pela P5 (coberto pelos A1.4-1, A1.4-4 e A1.4-6).
//! - O A1.1-2 só existe no build padrão (`#[cfg(not(feature = "candle"))]`): ele
//!   afirma a recusa do build sem `candle`, e o release CI roda os testes com a feature.
//! - O A1.1-7 (`stale_index`) não tem teste aqui: com as features padrão, a CLI não
//!   tem meio de gravar um manifesto que divirja do embedder da consulta (o `candle`
//!   recusa antes de abrir o índice). Pelo desenho, o lado `missing_index_manifest`
//!   fica no A1.1-8, e o `stale_index` nos testes de unidade de `src/store.rs`.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_latent-lynx");

fn amostra() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/sample.jsonl")
}

/// Roda o binário com `--embedder mock` na frente dos `args`. O stdin vem de
/// arquivo (modo index) ou é vazio, para não haver corrida de `BrokenPipe`.
fn rodar_mock(args: &[&str], stdin: Option<&Path>) -> Output {
    rodar(&[&["--embedder", "mock"], args].concat(), stdin)
}

fn rodar(args: &[&str], stdin: Option<&Path>) -> Output {
    let entrada = match stdin {
        Some(p) => Stdio::from(File::open(p).expect("abrir o JSONL de entrada")),
        None => Stdio::null(),
    };
    Command::new(BIN)
        .args(args)
        .stdin(entrada)
        .output()
        .expect("rodar o binário")
}

fn texto(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn s(p: &Path) -> &str {
    p.to_str().expect("caminho UTF-8")
}

/// Indexa `fixtures/sample.jsonl` com `mock` em `db` e confere que deu certo.
fn indexar_amostra(db: &Path) {
    let out = rodar_mock(&["--db", s(db)], Some(&amostra()));
    assert_eq!(
        out.status.code(),
        Some(0),
        "preparação: indexar a amostra falhou: {}",
        texto(&out.stderr)
    );
}

/// Grava `linhas` num JSONL dentro de `dir` e devolve o caminho.
fn jsonl(dir: &Path, nome: &str, linhas: &[String]) -> PathBuf {
    let caminho = dir.join(nome);
    let mut conteudo = linhas.join("\n");
    conteudo.push('\n');
    std::fs::write(&caminho, conteudo).expect("gravar o JSONL de entrada");
    caminho
}

#[cfg(not(feature = "candle"))]
#[test]
fn a1_1_2_build_padrao_recusa_candle_e_cita_a_feature() {
    let dir = tempfile::tempdir().expect("diretório temporário");
    let pesos = dir.path().join("pesos");
    std::fs::create_dir(&pesos).expect("criar o --model-dir vazio");
    let db = dir.path().join("lynx.db");
    let out = rodar(
        &[
            "--embedder",
            "candle",
            "--model-dir",
            s(&pesos),
            "--db",
            s(&db),
            "--query",
            "hello lynx sample",
        ],
        None,
    );
    let stderr = texto(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "stderr: {stderr}");
    assert!(out.stdout.is_empty(), "stdout deveria ser vazio");
    assert!(
        stderr.contains(
            "lynx: fatal: embedder=candle requires building with `--features candle` (see models/README.md)"
        ),
        "stderr não é o do README: {stderr}"
    );
    // "Nada é baixado", no que se vê de fora: o --model-dir continua vazio e o
    // --db não é criado.
    let no_dir = std::fs::read_dir(&pesos)
        .expect("ler o --model-dir")
        .count();
    assert_eq!(no_dir, 0, "o binário gravou arquivos no --model-dir");
    assert!(!db.exists(), "a recusa não pode criar o --db");
}

#[test]
fn a1_1_3_query_devolve_um_envelope_1_0_0_com_score_e_sem_parent_id() {
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    indexar_amostra(&db);
    let out = rodar_mock(
        &[
            "--db",
            s(&db),
            "--query",
            "hello lynx sample",
            "--top-k",
            "1",
        ],
        None,
    );
    let stderr = texto(&out.stderr);
    let stdout = texto(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "stderr: {stderr}");
    assert!(
        stdout.ends_with('\n') && !stdout.ends_with("\n\n"),
        "stdout deveria terminar em uma única newline: {stdout:?}"
    );
    assert_eq!(
        stdout.trim_end_matches('\n').lines().count(),
        1,
        "stdout deveria ter um único objeto JSON: {stdout:?}"
    );
    let envelope: serde_json::Value =
        serde_json::from_str(stdout.trim_end_matches('\n')).expect("stdout é um objeto JSON");
    assert!(envelope.is_object(), "stdout não é objeto: {stdout}");
    assert_eq!(envelope["contract_version"], "1.0.0", "{stdout}");
    assert_eq!(envelope["kind"], "lynx_query_hits", "{stdout}");
    let hits = envelope["hits"].as_array().expect("`hits` é uma lista");
    // A amostra tem 2 registros aceitos: com --top-k 1, sai exatamente 1 hit.
    assert_eq!(hits.len(), 1, "{stdout}");
    for hit in hits {
        let score = hit["score"].as_f64().expect("`score` numérico");
        let distance = hit["distance"].as_f64().expect("`distance` numérico");
        let esperado = 1.0 / (1.0 + distance);
        assert!(
            (score - esperado).abs() <= 1e-6,
            "score {score} != 1/(1+{distance}) = {esperado}"
        );
        assert!(
            hit.get("parent_id").is_none(),
            "`parent_id` nulo deveria sair do JSON: {hit}"
        );
    }
}

/// Indexa por `--input <arquivo>` (stdin vazio) e consulta sem `--top-k`: o padrão é 5.
#[test]
fn a1_1_3_index_por_input_e_top_k_padrao_5() {
    let dir = tempfile::tempdir().expect("diretório temporário");
    let linhas: Vec<String> = (0..7)
        .map(|i| format!(r#"{{"id":"r{i}","excerpt":"texto {i}"}}"#))
        .collect();
    let entrada = jsonl(dir.path(), "sete.jsonl", &linhas);
    let db = dir.path().join("lynx.db");
    let out = rodar_mock(&["--db", s(&db), "--input", s(&entrada)], None);
    let stderr = texto(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "stderr: {stderr}");
    assert!(out.stdout.is_empty(), "stdout deveria ser vazio");
    assert!(
        stderr.contains("lynx: done accepted=7 stored=7"),
        "stderr: {stderr}"
    );

    let consulta = rodar_mock(&["--db", s(&db), "--query", "texto 3"], None);
    let stderr = texto(&consulta.stderr);
    assert_eq!(consulta.status.code(), Some(0), "stderr: {stderr}");
    assert!(stderr.contains("top_k=5"), "stderr: {stderr}");
    let envelope: serde_json::Value =
        serde_json::from_slice(&consulta.stdout).expect("stdout é um objeto JSON");
    let hits = envelope["hits"].as_array().expect("`hits` é uma lista");
    assert_eq!(hits.len(), 5, "{envelope}");
    assert_eq!(hits[0]["id"], "r3", "{envelope}");
}

#[test]
fn a1_1_4_query_com_input_avisa_que_o_input_foi_ignorado() {
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    indexar_amostra(&db);
    // Um --input que não existe: se o binário tentasse lê-lo, falharia.
    let inexistente = dir.path().join("nao-existe.jsonl");
    let out = rodar_mock(
        &[
            "--db",
            s(&db),
            "--query",
            "hello",
            "--input",
            s(&inexistente),
        ],
        None,
    );
    let stderr = texto(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "stderr: {stderr}");
    assert!(
        stderr
            .lines()
            .any(|l| l.contains("--input") && l.contains("ignored")),
        "stderr sem o aviso de --input ignorado: {stderr}"
    );
}

#[test]
fn a1_1_5_query_so_com_espacos_falha_com_exit_1() {
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    indexar_amostra(&db);
    let out = rodar_mock(&["--db", s(&db), "--query", "   "], None);
    let stderr = texto(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "stderr: {stderr}");
    assert!(out.stdout.is_empty(), "stdout deveria ser vazio");
    assert!(
        stderr.contains("lynx: fatal: --query must be non-empty"),
        "stderr: {stderr}"
    );
}

#[test]
fn a1_1_6_record_acima_do_limite_e_pulado() {
    let dir = tempfile::tempdir().expect("diretório temporário");
    let grande = format!(r#"{{"id":"grande","excerpt":"{}"}}"#, "x".repeat(200));
    let pequena = r#"{"id":"ok","excerpt":"ok"}"#.to_string();

    // Uma linha grande e outra válida: a grande é pulada e a outra grava.
    let misto = jsonl(dir.path(), "misto.jsonl", &[grande.clone(), pequena]);
    let db = dir.path().join("misto.db");
    let out = rodar_mock(&["--db", s(&db), "--max-record-bytes", "64"], Some(&misto));
    let stderr = texto(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "stderr: {stderr}");
    assert!(
        stderr.contains("lynx: skip (record too large:"),
        "stderr: {stderr}"
    );
    assert!(out.stdout.is_empty(), "stdout deveria ser vazio");

    // Só a linha grande: nada é aceito, e o exit é 2.
    let so_grande = jsonl(dir.path(), "grande.jsonl", &[grande]);
    let db2 = dir.path().join("grande.db");
    let out2 = rodar_mock(
        &["--db", s(&db2), "--max-record-bytes", "64"],
        Some(&so_grande),
    );
    let stderr2 = texto(&out2.stderr);
    assert_eq!(out2.status.code(), Some(2), "stderr: {stderr2}");
    assert!(
        stderr2.contains("lynx: skip (record too large:"),
        "stderr: {stderr2}"
    );
    assert!(out2.stdout.is_empty(), "stdout deveria ser vazio");
}

/// Sem `--max-record-bytes`, o limite é 8 MiB por linha, contada a newline.
#[test]
fn a1_1_6_limite_padrao_de_8_mib() {
    const LIMITE: usize = 8 * 1024 * 1024;
    let dir = tempfile::tempdir().expect("diretório temporário");
    // Linha de `total` bytes, newline incluída.
    let linha = |id: &str, total: usize| {
        let vazia = format!(r#"{{"id":"{id}","excerpt":""}}"#);
        let enchimento = "x".repeat(total - 1 - vazia.len());
        format!(r#"{{"id":"{id}","excerpt":"{enchimento}"}}"#)
    };
    let entrada = jsonl(
        dir.path(),
        "limite.jsonl",
        &[linha("cabe", LIMITE), linha("passa", LIMITE + 1)],
    );
    let db = dir.path().join("lynx.db");
    let out = rodar_mock(&["--db", s(&db)], Some(&entrada));
    let stderr = texto(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "stderr: {stderr}");
    assert!(out.stdout.is_empty(), "stdout deveria ser vazio");
    assert!(
        stderr.contains(&format!("bytes > {LIMITE})")),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("lynx: done accepted=1 stored=1"),
        "stderr: {stderr}"
    );
}

#[test]
fn a1_1_8_db_inexistente_falha_fechado() {
    let dir = tempfile::tempdir().expect("diretório temporário");

    // Diretório pai existe, arquivo não: o índice não tem manifesto.
    let db = dir.path().join("nao-existe.db");
    let out = rodar_mock(&["--db", s(&db), "--query", "hello"], None);
    let stderr = texto(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "stderr: {stderr}");
    assert!(out.stdout.is_empty(), "stdout deveria ser vazio");
    assert!(
        stderr.contains("lynx: fatal: missing_index_manifest"),
        "stderr: {stderr}"
    );
    assert!(!db.exists(), "a consulta não pode criar o --db");

    // Diretório pai não existe: a abertura do banco falha.
    let db2 = dir.path().join("pai-inexistente").join("lynx.db");
    let out2 = rodar_mock(&["--db", s(&db2), "--query", "hello"], None);
    let stderr2 = texto(&out2.stderr);
    assert_eq!(out2.status.code(), Some(1), "stderr: {stderr2}");
    assert!(out2.stdout.is_empty(), "stdout deveria ser vazio");
    assert!(
        stderr2.contains("lynx: fatal: open db:"),
        "stderr: {stderr2}"
    );

    // O mesmo no modo index.
    let out3 = rodar_mock(&["--db", s(&db2)], Some(&amostra()));
    let stderr3 = texto(&out3.stderr);
    assert_eq!(out3.status.code(), Some(1), "stderr: {stderr3}");
    assert!(out3.stdout.is_empty(), "stdout deveria ser vazio");
    assert!(
        stderr3.contains("lynx: fatal: open db:"),
        "stderr: {stderr3}"
    );
}

#[test]
fn a1_1_9_jsonl_sem_registro_aceito_sai_com_exit_2() {
    let dir = tempfile::tempdir().expect("diretório temporário");
    let entrada = jsonl(
        dir.path(),
        "sem-excerpt.jsonl",
        &[
            r#"{"id":"a"}"#.to_string(),
            r#"{"type":"file","relPath":"b.txt","excerptStatus":"EXCERPT_OK"}"#.to_string(),
        ],
    );
    let db = dir.path().join("lynx.db");
    let out = rodar_mock(&["--db", s(&db)], Some(&entrada));
    let stderr = texto(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "stderr: {stderr}");
    assert!(out.stdout.is_empty(), "stdout deveria ser vazio");
    assert!(
        stderr.contains("lynx: no accepted records"),
        "stderr: {stderr}"
    );
}
