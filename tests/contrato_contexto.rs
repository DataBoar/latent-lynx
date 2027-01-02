//! Contratos de saída (M6.1, docs/desenho/M6.1.md): o `1.0.0` real e os exemplos do `2.0.0`.

mod contrato_comum;

use contrato_comum::valida;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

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
