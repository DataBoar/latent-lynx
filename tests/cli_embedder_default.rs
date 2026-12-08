//! Integration tests for the default embedder behavior (M1.4 / D1.4-7, D1.4-8).
//!
//! These tests run the binary via CARGO_BIN_EXE_latent-lynx with default features (no candle).
//! They use tempfile for databases and fixtures/sample.jsonl for input.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_latent-lynx");

fn amostra() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/sample.jsonl")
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

fn linhas_warn_mock(stderr: &str) -> usize {
    stderr
        .lines()
        .filter(|l| l.starts_with("lynx: WARN embedder=mock"))
        .count()
}

/// D1.4-7: explicit --embedder mock works and warns once per run.
/// Runs without candle feature, so no weights needed.
#[test]
fn d1_4_7_mock_explicit_works_and_warns_once() {
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");

    // Index with --embedder mock
    let idx = rodar(&["--db", s(&db), "--embedder", "mock"], Some(&amostra()));
    let idx_err = texto(&idx.stderr);

    // Query with --embedder mock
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
    let qry_err = texto(&qry.stderr);
    let qry_out = texto(&qry.stdout);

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
}

/// D1.4-8: documentation guard - all cargo run examples in docs use --features candle or --embedder mock
/// and no file contains the old "default is mock" phrasing.
#[test]
fn d1_4_8_documentation_guard() {
    // Files to check for cargo run examples
    let doc_files = [
        ("README.md", include_str!("../README.md")),
        ("docs/onboarding.md", include_str!("../docs/onboarding.md")),
        (
            "docs/onboarding.pt_BR.md",
            include_str!("../docs/onboarding.pt_BR.md"),
        ),
        (
            "docs/training/BROWN_BAG_OUTLINE.md",
            include_str!("../docs/training/BROWN_BAG_OUTLINE.md"),
        ),
        (
            "docs/training/BROWN_BAG_OUTLINE.pt_BR.md",
            include_str!("../docs/training/BROWN_BAG_OUTLINE.pt_BR.md"),
        ),
        ("models/README.md", include_str!("../models/README.md")),
    ];

    for (name, content) in &doc_files {
        for line in content.lines() {
            if line.contains("cargo run --")
                && !line.contains("--features candle")
                && !line.contains("--embedder mock")
            {
                panic!(
                    "{name}: found 'cargo run --' without --features candle or --embedder mock: {line}"
                );
            }
        }
    }

    // Also check CHANGELOG.md
    let changelog = include_str!("../CHANGELOG.md");
    for (name, content) in
        std::iter::once(("CHANGELOG.md", changelog)).chain(doc_files.iter().cloned())
    {
        // Old phrasings that should no longer exist
        let forbidden = [
            "`MockEmbedder` (default)",
            "default: MockEmbedder",
            "O embedder default é `mock`",
            "| Default embedder | **`MockEmbedder`**",
            "| Embedder default | **`MockEmbedder`**",
        ];
        for phrase in &forbidden {
            assert!(
                !content.contains(phrase),
                "{name}: contains forbidden phrase '{phrase}'"
            );
        }
    }
}
