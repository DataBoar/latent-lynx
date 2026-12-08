//! Teste de integração D1.2-2: flag `--version` imprime a versão correta.

use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_latent-lynx");

fn rodar(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("rodar o binário")
}

fn texto(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn d1_2_2_version_flag_prints_correct_version() {
    let out = rodar(&["--version"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "exit != 0: stderr={}",
        texto(&out.stderr)
    );
    let stdout = texto(&out.stdout).trim().to_string();
    let expected = format!("latent-lynx {}", env!("CARGO_PKG_VERSION"));
    assert_eq!(
        stdout, expected,
        "stdout='{}' != expected='{}'",
        stdout, expected
    );
    assert!(
        out.stderr.is_empty(),
        "stderr deve ser vazio: {:?}",
        texto(&out.stderr)
    );
}
