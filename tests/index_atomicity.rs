//! Index run is all-or-nothing, and `--query` never writes (ADR-0011).
//!
//! Black box through the binary with `--embedder mock`: no weights, no `candle`.

use rusqlite::Connection;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_latent-lynx");

fn lynx(db: &Path) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.args(["--embedder", "mock", "--db"]).arg(db);
    cmd
}

fn index(db: &Path, jsonl: &str) -> Output {
    let input = db.with_extension("jsonl");
    std::fs::write(&input, jsonl).expect("write input");
    lynx(db)
        .arg("--input")
        .arg(&input)
        .output()
        .expect("run index")
}

fn query(db: &Path, text: &str) -> Output {
    lynx(db)
        .args(["--query", text])
        .stdin(Stdio::null())
        .output()
        .expect("run query")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn count(db: &Path, table: &str) -> i64 {
    Connection::open(db)
        .expect("open db")
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .expect("count")
}

fn fingerprint(db: &Path) -> String {
    Connection::open(db)
        .expect("open db")
        .query_row("SELECT source_fingerprint FROM index_manifest", [], |r| {
            r.get(0)
        })
        .expect("fingerprint")
}

/// Starts an index run on a pipe, feeds `records` and returns once they were all processed:
/// the trailing malformed line only shows up on stderr after every record before it.
fn index_in_progress(db: &Path, records: usize) -> Child {
    let mut child = lynx(db)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn index");
    let stdin = child.stdin.as_mut().expect("stdin");
    let body = "x".repeat(1000);
    for i in 0..records {
        writeln!(stdin, r#"{{"id":"new-{i}","excerpt":"{i} {body}"}}"#).expect("feed record");
    }
    writeln!(stdin, "not json").expect("feed marker");
    stdin.flush().expect("flush");
    let mut lines = BufReader::new(child.stderr.as_mut().expect("stderr")).lines();
    assert!(
        lines.any(|l| l.expect("stderr line").contains("malformed json")),
        "index ended before the marker"
    );
    child
}

#[test]
fn killed_first_run_leaves_a_reusable_db() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = dir.path().join("lynx.db");
    let mut child = index_in_progress(&db, 20);
    child.kill().expect("kill");
    child.wait().expect("wait");

    // Not even the schema: it is created in the transaction of the run.
    assert_eq!(count(&db, "sqlite_master"), 0);
    assert!(stderr(&query(&db, "x")).contains("lynx: fatal: missing_index_manifest"));
    let out = index(&db, "{\"id\":\"a\",\"excerpt\":\"a\"}\n");
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
}

#[test]
fn query_during_a_large_reindex_sees_the_previous_index() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = dir.path().join("lynx.db");
    assert_eq!(
        index(&db, "{\"id\":\"old\",\"excerpt\":\"old\"}\n")
            .status
            .code(),
        Some(0)
    );
    // Larger than the default 2 MB page cache, so a cache spill would lock readers out.
    let mut child = index_in_progress(&db, 4000);
    let out = query(&db, "old");
    child.kill().expect("kill");
    child.wait().expect("wait");

    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).expect("envelope");
    let ids: Vec<&str> = json["hits"]
        .as_array()
        .expect("hits")
        .iter()
        .map(|h| h["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, ["old"]);
}

#[test]
fn unreadable_input_is_fatal_and_keeps_the_index() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = dir.path().join("lynx.db");
    assert_eq!(
        index(&db, "{\"id\":\"a\",\"excerpt\":\"a\"}\n")
            .status
            .code(),
        Some(0)
    );
    let before = fingerprint(&db);
    // Opening a directory works on Linux; reading it fails.
    let out = lynx(&db)
        .arg("--input")
        .arg(dir.path())
        .output()
        .expect("run index");
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("lynx: fatal: read input: "),
        "{}",
        stderr(&out)
    );
    assert_eq!(fingerprint(&db), before);
}

#[test]
fn fingerprint_describes_the_whole_index_after_an_incremental_run() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (a, b) = (
        "{\"id\":\"a\",\"excerpt\":\"a\"}\n",
        "{\"id\":\"b\",\"excerpt\":\"b\",\"source_hash\":\"h\"}\n",
    );
    let once = dir.path().join("once.db");
    let twice = dir.path().join("twice.db");
    assert_eq!(index(&once, &format!("{a}{b}")).status.code(), Some(0));
    assert_eq!(index(&twice, a).status.code(), Some(0));
    assert_eq!(index(&twice, b).status.code(), Some(0));
    assert_eq!(fingerprint(&twice), fingerprint(&once));
}

#[test]
fn query_on_a_missing_db_does_not_create_it() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = dir.path().join("lynx.db");
    let out = query(&db, "x");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(
        stderr(&out).contains("lynx: fatal: missing_index_manifest"),
        "{}",
        stderr(&out)
    );
    assert!(!db.exists(), "--query created the db");
}

#[test]
fn index_from_a_newer_schema_is_refused_in_both_modes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = dir.path().join("lynx.db");
    let record = "{\"id\":\"a\",\"excerpt\":\"a\"}\n";
    assert_eq!(index(&db, record).status.code(), Some(0));
    Connection::open(&db)
        .expect("open db")
        .execute("UPDATE index_manifest SET schema_version = 3", [])
        .expect("bump schema");
    for out in [query(&db, "a"), index(&db, record)] {
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
        assert!(
            stderr(&out).contains("lynx: fatal: index_schema_unsupported: index=3 supported=2"),
            "{}",
            stderr(&out)
        );
    }
}

/// The output can be larger than the pipe, and the reader decides when to drain it.
#[test]
fn query_with_a_stalled_reader_does_not_block_an_index_run() {
    for contract in ["1.0.0", "2.0.0"] {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = dir.path().join("lynx.db");
        let input = dir.path().join("in.jsonl");
        let body = "x".repeat(60_000);
        let jsonl: String = (0..5)
            .map(|i| format!("{{\"id\":\"big-{i}\",\"excerpt\":\"{i} {body}\"}}\n"))
            .collect();
        std::fs::write(&input, jsonl).expect("write input");
        let reindex = || {
            lynx(&db)
                .args(["--namespace", "a", "--input"])
                .arg(&input)
                .output()
                .expect("run index")
        };
        assert!(reindex().status.success());

        let mut cmd = lynx(&db);
        cmd.args(["--query", "x", "--contract", contract]);
        if contract == "2.0.0" {
            cmd.args(["--namespace", "a"]);
        }
        let mut reader = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn query");
        let mut first = [0u8; 1];
        let stdout = reader.stdout.as_mut().expect("stdout");
        stdout.read_exact(&mut first).expect("first byte");

        let out = reindex();
        reader.kill().expect("kill query");
        reader.wait().expect("reap query");
        assert!(out.status.success(), "{contract}: {}", stderr(&out));
    }
}
