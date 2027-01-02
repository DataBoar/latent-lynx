//! Source-agnostic JSONL ingest (issue #2) with per-record size cap (issue #9).
//!
//! Core contract: `{ excerpt, id|path }` plus optional `source_hash`.
//! Quati (`type` / `excerptStatus`) is an optional adapter in `crate::quati`.

use crate::quati::{evaluate_line, QuatiFileLine};
use serde::Deserialize;
use std::io::{BufRead, Write};

/// Canonical embedding width (all-MiniLM-L6-v2).
pub const EMBEDDING_DIM: usize = 384;

/// Per-record JSONL cap (CWE-400). Default 8 MiB; override via `--max-record-bytes`.
pub const MAX_RECORD_BYTES: usize = 8 * 1024 * 1024;

/// Cap for `path`/`id`, in bytes (issue #83). Linux `PATH_MAX`.
pub const MAX_PATH_BYTES: usize = 4096;

/// Cap for `namespace`, `corpus` and `source`, in bytes (ADR-0013).
pub const MAX_LABEL_BYTES: usize = 256;

/// Record accepted for embedding + store.
#[derive(Debug, Clone)]
pub struct AcceptedRecord {
    pub path: String,
    pub excerpt: String,
    pub source_hash: Option<String>,
    /// Producer labels, read only with [`JsonlIter::with_labels`].
    pub corpus: Option<String>,
    pub source: Option<String>,
}

/// Outcome of one JSON object.
#[derive(Debug)]
pub enum LineOutcome {
    Accepted(AcceptedRecord),
    Skipped { reason: &'static str },
}

#[derive(Debug, Deserialize)]
struct AgnosticLine {
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    excerpt: Option<String>,
    #[serde(default)]
    source_hash: Option<String>,
}

fn looks_like_quati(v: &serde_json::Value) -> bool {
    let Some(obj) = v.as_object() else {
        return false;
    };
    if obj.contains_key("excerptStatus") {
        return true;
    }
    matches!(
        obj.get("type").and_then(|t| t.as_str()),
        Some("file" | "meta")
    )
}

fn evaluate_agnostic(line: AgnosticLine) -> LineOutcome {
    let excerpt = match line.excerpt {
        Some(ref e) if !e.is_empty() => e.clone(),
        _ => {
            return LineOutcome::Skipped {
                reason: "empty or missing excerpt",
            };
        }
    };
    let path = line
        .path
        .filter(|p| !p.is_empty())
        .or_else(|| line.id.filter(|p| !p.is_empty()));
    let Some(path) = path else {
        return LineOutcome::Skipped {
            reason: "missing path/id",
        };
    };
    LineOutcome::Accepted(AcceptedRecord {
        path,
        excerpt,
        source_hash: line.source_hash,
        corpus: None,
        source: None,
    })
}

/// `path` is an opaque identifier (ADR-0012): `..`, absolute paths and prefixes such as `kp:`
/// are valid. Control characters are not: they forge lines in the terminal, in the log and in
/// the tab-separated fingerprint.
fn check_path(outcome: LineOutcome) -> LineOutcome {
    let LineOutcome::Accepted(rec) = &outcome else {
        return outcome;
    };
    if rec.path.len() > MAX_PATH_BYTES {
        return LineOutcome::Skipped {
            reason: "path/id too long",
        };
    }
    if rec.path.chars().any(char::is_control) {
        return LineOutcome::Skipped {
            reason: "control character in path/id",
        };
    }
    outcome
}

/// The serde message for this case quotes the value, which may be personal data.
const WRONG_TYPE: &str = "malformed json: a field has the wrong type";

/// A label is 1 to [`MAX_LABEL_BYTES`] bytes without control characters.
pub fn valid_label(label: &str) -> bool {
    (1..=MAX_LABEL_BYTES).contains(&label.len()) && !label.chars().any(char::is_control)
}

/// Reads an optional label. `Err` means present but invalid; JSON `null` counts as absent.
fn read_label(value: &serde_json::Value, key: &str) -> Result<Option<String>, ()> {
    match value.get(key) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(s)) if valid_label(s) => Ok(Some(s.clone())),
        Some(_) => Err(()),
    }
}

fn evaluate_json_line(trimmed: &str, labels: bool) -> Result<LineOutcome, String> {
    let value: serde_json::Value =
        serde_json::from_str(trimmed).map_err(|e| format!("malformed json: {e}"))?;
    let (corpus, source) = if labels {
        (read_label(&value, "corpus"), read_label(&value, "source"))
    } else {
        (Ok(None), Ok(None))
    };
    let outcome = if looks_like_quati(&value) {
        let parsed: QuatiFileLine =
            serde_json::from_value(value).map_err(|_| WRONG_TYPE.to_string())?;
        check_path(evaluate_line(parsed))
    } else {
        let parsed: AgnosticLine =
            serde_json::from_value(value).map_err(|_| WRONG_TYPE.to_string())?;
        check_path(evaluate_agnostic(parsed))
    };
    Ok(match (outcome, corpus, source) {
        (LineOutcome::Accepted(rec), Ok(corpus), Ok(source))
            if !labels
                || rec
                    .source_hash
                    .as_deref()
                    .is_none_or(|h| h.is_empty() || valid_label(h)) =>
        {
            LineOutcome::Accepted(AcceptedRecord {
                corpus,
                source,
                ..rec
            })
        }
        (LineOutcome::Accepted(_), _, _) => LineOutcome::Skipped {
            reason: "invalid corpus/source/source_hash",
        },
        (skipped, _, _) => skipped,
    })
}

/// JSONL with default [`MAX_RECORD_BYTES`].
#[allow(dead_code)] // used from `#[cfg(test)]` and as the public default helper
pub fn iter_jsonl<R: BufRead, E: Write>(reader: R, err: E) -> impl Iterator<Item = AcceptedRecord> {
    iter_jsonl_limited(reader, err, MAX_RECORD_BYTES)
}

/// Same as [`iter_jsonl`] with a configurable cap.
pub fn iter_jsonl_limited<R: BufRead, E: Write>(
    reader: R,
    err: E,
    max_record_bytes: usize,
) -> JsonlIter<R, E> {
    JsonlIter {
        reader,
        err,
        buf: Vec::new(),
        max_record_bytes: max_record_bytes.max(1),
        io_error: None,
        labels: false,
    }
}

pub struct JsonlIter<R, E> {
    reader: R,
    err: E,
    buf: Vec<u8>,
    max_record_bytes: usize,
    io_error: Option<std::io::Error>,
    labels: bool,
}

impl<R, E> JsonlIter<R, E> {
    /// Also read the optional `corpus` and `source` labels. Off by default, so a producer that
    /// already sends those keys with another meaning keeps working on an index without namespace.
    pub fn with_labels(mut self, on: bool) -> Self {
        self.labels = on;
        self
    }

    /// The read error that ended the iteration early. `None` means a real end of input.
    pub fn io_error(&self) -> Option<&std::io::Error> {
        self.io_error.as_ref()
    }
}

enum RecordRead {
    Eof,
    Line,
    TooLarge { observed: usize },
}

fn discard_until_newline<R: BufRead>(reader: &mut R) -> std::io::Result<()> {
    loop {
        let avail = reader.fill_buf()?;
        if avail.is_empty() {
            return Ok(());
        }
        if let Some(i) = avail.iter().position(|&b| b == b'\n') {
            reader.consume(i + 1);
            return Ok(());
        }
        let n = avail.len();
        reader.consume(n);
    }
}

fn read_capped_record<R: BufRead>(
    reader: &mut R,
    buf: &mut Vec<u8>,
    max_bytes: usize,
) -> std::io::Result<RecordRead> {
    buf.clear();
    loop {
        let avail = reader.fill_buf()?;
        if avail.is_empty() {
            if buf.is_empty() {
                return Ok(RecordRead::Eof);
            }
            return Ok(RecordRead::Line);
        }
        if let Some(i) = avail.iter().position(|&b| b == b'\n') {
            let chunk = i + 1;
            if buf.len().saturating_add(chunk) > max_bytes {
                let observed = buf.len() + chunk;
                reader.consume(chunk);
                buf.clear();
                return Ok(RecordRead::TooLarge { observed });
            }
            buf.extend_from_slice(&avail[..chunk]);
            reader.consume(chunk);
            return Ok(RecordRead::Line);
        }
        if buf.len().saturating_add(avail.len()) > max_bytes {
            let observed = buf.len() + avail.len();
            let n = avail.len();
            reader.consume(n);
            discard_until_newline(reader)?;
            buf.clear();
            return Ok(RecordRead::TooLarge { observed });
        }
        let n = avail.len();
        buf.extend_from_slice(avail);
        reader.consume(n);
    }
}

impl<R: BufRead, E: Write> Iterator for JsonlIter<R, E> {
    type Item = AcceptedRecord;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            match read_capped_record(&mut self.reader, &mut self.buf, self.max_record_bytes) {
                Ok(RecordRead::Eof) => return None,
                Err(e) => {
                    let _ = writeln!(self.err, "lynx: skip (io): {e}");
                    self.io_error = Some(e);
                    return None;
                }
                Ok(RecordRead::TooLarge { observed }) => {
                    let _ = writeln!(
                        self.err,
                        "lynx: skip (record too large: {observed} bytes > {})",
                        self.max_record_bytes
                    );
                    continue;
                }
                Ok(RecordRead::Line) => {
                    let line = match std::str::from_utf8(&self.buf) {
                        Ok(s) => s,
                        Err(e) => {
                            let _ = writeln!(self.err, "lynx: skip (utf8): {e}");
                            continue;
                        }
                    };
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    match evaluate_json_line(trimmed, self.labels) {
                        Ok(LineOutcome::Accepted(rec)) => return Some(rec),
                        Ok(LineOutcome::Skipped { reason }) => {
                            let _ = writeln!(self.err, "lynx: skip ({reason})");
                            continue;
                        }
                        Err(e) => {
                            let _ = writeln!(self.err, "lynx: skip ({e})");
                            continue;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_agnostic_path_excerpt() {
        let input = "{\"path\":\"x\",\"excerpt\":\"hello\"}\n";
        let recs: Vec<_> = iter_jsonl(input.as_bytes(), std::io::sink()).collect();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].path, "x");
        assert_eq!(recs[0].excerpt, "hello");
    }

    #[test]
    fn accepts_agnostic_id_alias() {
        let input = "{\"id\":\"doc-1\",\"excerpt\":\"z\"}\n";
        let recs: Vec<_> = iter_jsonl(input.as_bytes(), std::io::sink()).collect();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].path, "doc-1");
    }

    fn accepted_paths(path: &str) -> (Vec<String>, String) {
        let lines = [
            serde_json::json!({"path": path, "excerpt": "x"}),
            serde_json::json!({"id": path, "excerpt": "x"}),
            serde_json::json!({"type": "file", "relPath": path, "excerpt": "x", "excerptStatus": "EXCERPT_OK"}),
        ];
        let input = lines.map(|l| format!("{l}\n")).concat();
        let mut err = Vec::new();
        let paths = iter_jsonl(input.as_bytes(), &mut err)
            .map(|r| r.path)
            .collect();
        (paths, String::from_utf8(err).expect("utf8"))
    }

    #[test]
    fn path_with_control_character_is_skipped() {
        for path in ["a\nb", "a\tb", "a\0b", "a\u{1b}[2Jb", "a\u{9b}b"] {
            let (paths, err) = accepted_paths(path);
            assert!(paths.is_empty(), "accepted {path:?}");
            assert_eq!(err.matches("control character in path/id").count(), 3);
        }
    }

    #[test]
    fn path_length_is_capped() {
        assert_eq!(accepted_paths(&"p".repeat(MAX_PATH_BYTES)).0.len(), 3);
        let (paths, err) = accepted_paths(&"p".repeat(MAX_PATH_BYTES + 1));
        assert!(paths.is_empty());
        assert_eq!(err.matches("path/id too long").count(), 3);
    }

    #[test]
    fn path_is_an_opaque_identifier() {
        for path in [
            "/abs/incident.md",
            "../x",
            "C:\\a b\\ação.txt",
            "kp:9f86:src/main.rs",
        ] {
            assert_eq!(accepted_paths(path).0, [path; 3]);
        }
    }

    #[test]
    fn quati_adapter_still_requires_excerpt_ok() {
        let input =
            "{\"type\":\"file\",\"relPath\":\"x\",\"excerpt\":\"y\",\"excerptStatus\":\"\"}\n";
        let mut err = Vec::new();
        let recs: Vec<_> = iter_jsonl(input.as_bytes(), &mut err).collect();
        assert!(recs.is_empty());
        assert!(String::from_utf8_lossy(&err).contains("excerptStatus"));
    }

    #[test]
    fn malformed_json_does_not_panic() {
        let input = "{not json}\n{\"path\":\"x\",\"excerpt\":\"y\"}\n";
        let mut err = Vec::new();
        let recs: Vec<_> = iter_jsonl(input.as_bytes(), &mut err).collect();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].path, "x");
        assert!(String::from_utf8_lossy(&err).contains("malformed"));
    }

    #[test]
    fn oversized_record_is_skipped_without_aborting_later_rows() {
        let max = 80usize;
        let huge = "A".repeat(max + 8);
        let input = format!(
            "{{\"path\":\"big\",\"excerpt\":\"{huge}\"}}\n{{\"path\":\"ok\",\"excerpt\":\"y\"}}\n"
        );
        let mut err = Vec::new();
        let recs: Vec<_> = iter_jsonl_limited(input.as_bytes(), &mut err, max).collect();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].path, "ok");
        assert!(String::from_utf8_lossy(&err).contains("record too large"));
    }

    #[test]
    fn record_at_exact_limit_is_accepted() {
        let line = "{\"path\":\"x\",\"excerpt\":\"hello\"}\n".to_string();
        let max = line.len();
        let mut err = Vec::new();
        let recs: Vec<_> = iter_jsonl_limited(line.as_bytes(), &mut err, max).collect();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].path, "x");
        assert!(err.is_empty());
    }
}
