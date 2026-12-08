//! Aceitação da M1.4 (#50): o embedder padrão da CLI passa a ser `candle`.
//!
//! Caixa-preta pelo binário (`docs/desenho/M1.4.md`, A1.4-1 a A1.4-8), com a
//! marca de pendente do ADR-0004. A preparação e a execução ficam fora do
//! `pendente`; dentro dele, só as asserções sobre o que já foi coletado.
//! Os testes que mudam com a feature escolhem a expectativa por
//! `cfg!(feature = "candle")`.

mod comum;
use comum::pendente;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_latent-lynx");

fn amostra() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/sample.jsonl")
}

/// Roda o binário. `stdin`: um arquivo (modo index) ou nada (`Stdio::null`).
/// O stdin vem de arquivo, e não de pipe escrito pelo teste, para não haver
/// corrida de `BrokenPipe` quando o binário recusa antes de ler.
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

/// Trecho que a recusa do `candle` padrão cita, por build.
fn falta_sem_model_dir() -> &'static str {
    if cfg!(feature = "candle") {
        "--model-dir"
    } else {
        "--features candle"
    }
}

fn linhas_warn_mock(stderr: &str) -> usize {
    stderr
        .lines()
        .filter(|l| l.starts_with("lynx: WARN embedder=mock"))
        .count()
}

#[test]
#[should_panic(expected = "PENDENTE[A1.4-1]")]
fn a1_4_1_index_sem_embedder_e_sem_model_dir_falha_fechado() {
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    let out = rodar(&["--db", s(&db)], Some(&amostra()));
    let stderr = texto(&out.stderr);
    let db_criado = db.exists();
    let falta = falta_sem_model_dir();
    pendente("A1.4-1", || {
        assert_eq!(out.status.code(), Some(1), "stderr: {stderr}");
        assert!(out.stdout.is_empty(), "stdout deveria ser vazio");
        assert!(!db_criado, "a recusa não pode criar o --db");
        assert!(
            stderr.lines().any(
                |l| l.starts_with("lynx: fatal: embedder=candle requires") && l.contains(falta)
            ),
            "stderr sem a recusa do candle citando `{falta}`: {stderr}"
        );
    });
}

#[test]
#[should_panic(expected = "PENDENTE[A1.4-2]")]
fn a1_4_2_query_sem_embedder_e_sem_model_dir_falha_fechado() {
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    let out = rodar(&["--db", s(&db), "--query", "x"], None);
    let stderr = texto(&out.stderr);
    let db_criado = db.exists();
    let falta = falta_sem_model_dir();
    pendente("A1.4-2", || {
        assert_eq!(out.status.code(), Some(1), "stderr: {stderr}");
        assert!(out.stdout.is_empty(), "stdout deveria ser vazio");
        assert!(!db_criado, "a recusa não pode criar o --db");
        assert!(
            stderr.lines().any(
                |l| l.starts_with("lynx: fatal: embedder=candle requires") && l.contains(falta)
            ),
            "stderr sem a recusa do candle citando `{falta}`: {stderr}"
        );
    });
}

#[test]
#[should_panic(expected = "PENDENTE[A1.4-3]")]
fn a1_4_3_model_dir_vazio_falha_fechado_sem_criar_nada() {
    let dir = tempfile::tempdir().expect("diretório temporário");
    let pesos = tempfile::tempdir().expect("diretório de pesos vazio");
    let db = dir.path().join("lynx.db");
    let out = rodar(
        &["--db", s(&db), "--model-dir", s(pesos.path())],
        Some(&amostra()),
    );
    let stderr = texto(&out.stderr);
    let db_criado = db.exists();
    let pesos_vazio = std::fs::read_dir(pesos.path())
        .expect("ler o diretório de pesos")
        .next()
        .is_none();
    let trecho = if cfg!(feature = "candle") {
        "missing"
    } else {
        "--features candle"
    };
    pendente("A1.4-3", || {
        assert_eq!(out.status.code(), Some(1), "stderr: {stderr}");
        assert!(out.stdout.is_empty(), "stdout deveria ser vazio");
        assert!(!db_criado, "a recusa não pode criar o --db");
        assert!(pesos_vazio, "o --model-dir deveria continuar vazio");
        assert!(
            stderr.contains("lynx: fatal:") && stderr.contains(trecho),
            "stderr sem `lynx: fatal:` e `{trecho}`: {stderr}"
        );
    });
}

#[test]
#[should_panic(expected = "PENDENTE[A1.4-4]")]
fn a1_4_4_mock_explicito_funciona_e_avisa_uma_vez() {
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    let idx = rodar(&["--db", s(&db), "--embedder", "mock"], Some(&amostra()));
    let qry = rodar(
        &[
            "--db",
            s(&db),
            "--embedder",
            "mock",
            "--query",
            "hello lynx sample",
        ],
        None,
    );
    let idx_err = texto(&idx.stderr);
    let qry_err = texto(&qry.stderr);
    let qry_out = texto(&qry.stdout);
    pendente("A1.4-4", || {
        assert_eq!(idx.status.code(), Some(0), "index stderr: {idx_err}");
        assert_eq!(qry.status.code(), Some(0), "query stderr: {qry_err}");
        for (modo, err) in [("index", &idx_err), ("query", &qry_err)] {
            assert!(
                err.contains("embedder=mock-sha256-384"),
                "{modo}: stderr sem embedder=mock-sha256-384: {err}"
            );
            assert_eq!(
                linhas_warn_mock(err),
                1,
                "{modo}: esperava exatamente uma linha `lynx: WARN embedder=mock`: {err}"
            );
        }
        let v: serde_json::Value = serde_json::from_str(&qry_out)
            .unwrap_or_else(|e| panic!("stdout não é um único objeto JSON ({e}): {qry_out}"));
        assert_eq!(v["kind"], "lynx_query_hits", "stdout: {qry_out}");
        assert!(!qry_out.contains("WARN"), "a linha WARN vazou no stdout");
    });
}

#[test]
#[should_panic(expected = "PENDENTE[A1.4-5]")]
fn a1_4_5_embedder_vazio_e_recusado() {
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    let out = rodar(&["--db", s(&db), "--embedder", ""], Some(&amostra()));
    let stderr = texto(&out.stderr);
    let db_criado = db.exists();
    pendente("A1.4-5", || {
        assert_eq!(out.status.code(), Some(1), "stderr: {stderr}");
        assert!(out.stdout.is_empty(), "stdout deveria ser vazio");
        assert!(!db_criado, "a recusa não pode criar o --db");
        assert!(
            stderr.contains("lynx: fatal: unknown embedder ''"),
            "stderr: {stderr}"
        );
    });
}

#[test]
#[should_panic(expected = "PENDENTE[A1.4-6]")]
fn a1_4_6_help_mostra_padrao_candle() {
    let out = rodar(&["--help"], None);
    let stdout = texto(&out.stdout);
    pendente("A1.4-6", || {
        assert_eq!(out.status.code(), Some(0));
        assert!(stdout.contains("[default: candle]"), "help: {stdout}");
        assert!(!stdout.contains("[default: mock]"), "help: {stdout}");
    });
}

#[cfg(feature = "candle")]
#[test]
#[should_panic(expected = "PENDENTE[A1.4-7]")]
fn a1_4_7_padrao_com_pesos_usa_candle() {
    let pesos = comum::pesos_ou_pendente("A1.4-7");
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    let idx = rodar(
        &["--db", s(&db), "--model-dir", s(&pesos)],
        Some(&amostra()),
    );
    let qry = rodar(
        &[
            "--db",
            s(&db),
            "--model-dir",
            s(&pesos),
            "--query",
            "hello lynx sample",
        ],
        None,
    );
    let idx_err = texto(&idx.stderr);
    let qry_err = texto(&qry.stderr);
    let qry_out = texto(&qry.stdout);
    pendente("A1.4-7", || {
        assert_eq!(idx.status.code(), Some(0), "index stderr: {idx_err}");
        assert_eq!(qry.status.code(), Some(0), "query stderr: {qry_err}");
        for (modo, err) in [("index", &idx_err), ("query", &qry_err)] {
            assert!(
                err.contains("embedder=candle-minilm-l6-v2"),
                "{modo}: stderr sem embedder=candle-minilm-l6-v2: {err}"
            );
            assert_eq!(linhas_warn_mock(err), 0, "{modo}: WARN do mock: {err}");
        }
        let v: serde_json::Value = serde_json::from_str(&qry_out)
            .unwrap_or_else(|e| panic!("stdout não é um único objeto JSON ({e}): {qry_out}"));
        assert_eq!(v["contract_version"], "1.0.0", "stdout: {qry_out}");
        assert_eq!(v["kind"], "lynx_query_hits", "stdout: {qry_out}");
    });
}

#[cfg(feature = "candle")]
#[test]
#[should_panic(expected = "PENDENTE[A1.4-8]")]
fn a1_4_8_indice_do_mock_e_recusado_pelo_padrao() {
    let pesos = comum::pesos_ou_pendente("A1.4-8");
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    let idx = rodar(&["--db", s(&db), "--embedder", "mock"], Some(&amostra()));
    assert_eq!(
        idx.status.code(),
        Some(0),
        "preparação: indexar com --embedder mock: {}",
        texto(&idx.stderr)
    );
    let qry = rodar(
        &[
            "--db",
            s(&db),
            "--model-dir",
            s(&pesos),
            "--query",
            "hello lynx sample",
        ],
        None,
    );
    let qry_err = texto(&qry.stderr);
    pendente("A1.4-8", || {
        assert_eq!(qry.status.code(), Some(1), "stderr: {qry_err}");
        assert!(qry.stdout.is_empty(), "stdout deveria ser vazio");
        assert!(
            qry_err.contains("stale_index:embedder_mismatch"),
            "stderr: {qry_err}"
        );
    });
}
