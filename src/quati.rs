//! Parse Quirky Quati `.jsonl` (campo `excerpt`) — fail-graceful, nunca panic.

use serde::Deserialize;
use std::io::{BufRead, Write};

/// Dimensão canônica do scaffold (all-MiniLM-L6-v2).
pub const EMBEDDING_DIM: usize = 384;

/// Teto por registro JSONL (CWE-400). `BufRead::lines` does not cap size; a
/// record without a newline would grow until OOM. Default 8 MiB; override via
/// `iter_jsonl_limited` / `--max-record-bytes`.
pub const MAX_RECORD_BYTES: usize = 8 * 1024 * 1024;

/// Linha de arquivo do inventário Quati (campos relevantes).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuatiFileLine {
    #[serde(default)]
    pub r#type: Option<String>,
    #[serde(default)]
    pub rel_path: Option<String>,
    #[serde(default)]
    pub full_name: Option<String>,
    #[serde(default)]
    pub hash: Option<String>,
    #[serde(default)]
    pub excerpt: Option<String>,
    #[serde(default)]
    pub excerpt_status: Option<String>,
}

/// Registro aceito para embedding + store.
#[derive(Debug, Clone)]
pub struct AcceptedRecord {
    pub path: String,
    pub excerpt: String,
    pub source_hash: Option<String>,
}

/// Resultado de uma linha do JSONL.
#[derive(Debug)]
pub enum LineOutcome {
    Accepted(AcceptedRecord),
    Skipped { reason: &'static str },
}

/// Avalia uma linha JSON já desserializada.
pub fn evaluate_line(line: QuatiFileLine) -> LineOutcome {
    let ty = line.r#type.as_deref().unwrap_or("");
    if ty == "meta" {
        return LineOutcome::Skipped { reason: "meta" };
    }
    if ty != "file" {
        return LineOutcome::Skipped {
            reason: "non-file type",
        };
    }

    let status = line.excerpt_status.as_deref().unwrap_or("");
    if status != "EXCERPT_OK" {
        return LineOutcome::Skipped {
            reason: "excerptStatus != EXCERPT_OK",
        };
    }

    let excerpt = match line.excerpt {
        Some(ref e) if !e.is_empty() => e.clone(),
        _ => {
            return LineOutcome::Skipped {
                reason: "empty or missing excerpt",
            };
        }
    };

    let path = line
        .rel_path
        .filter(|p| !p.is_empty())
        .or(line.full_name.filter(|p| !p.is_empty()));

    let Some(path) = path else {
        return LineOutcome::Skipped {
            reason: "missing relPath/fullName",
        };
    };

    LineOutcome::Accepted(AcceptedRecord {
        path,
        excerpt,
        source_hash: line.hash,
    })
}

/// Lê JSONL registro a registro com teto de bytes (issue #9 / CWE-400).
/// Linha malformada ou oversized → loga em `err` e pula (sem panic).
pub fn iter_jsonl<R: BufRead, E: Write>(reader: R, err: E) -> impl Iterator<Item = AcceptedRecord> {
    iter_jsonl_limited(reader, err, MAX_RECORD_BYTES)
}

/// Igual a [`iter_jsonl`], com teto configurável (testes + `--max-record-bytes`).
pub fn iter_jsonl_limited<R: BufRead, E: Write>(
    reader: R,
    err: E,
    max_record_bytes: usize,
) -> impl Iterator<Item = AcceptedRecord> {
    JsonlIter {
        reader,
        err,
        buf: Vec::new(),
        max_record_bytes: max_record_bytes.max(1),
    }
}

struct JsonlIter<R, E> {
    reader: R,
    err: E,
    buf: Vec<u8>,
    max_record_bytes: usize,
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
        // Current fill has no newline.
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
                    let parsed: QuatiFileLine = match serde_json::from_str(trimmed) {
                        Ok(v) => v,
                        Err(e) => {
                            let _ = writeln!(self.err, "lynx: skip (malformed json): {e}");
                            continue;
                        }
                    };
                    match evaluate_line(parsed) {
                        LineOutcome::Accepted(rec) => return Some(rec),
                        LineOutcome::Skipped { reason } => {
                            let _ = writeln!(self.err, "lynx: skip ({reason})");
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
    fn accepts_excerpt_ok() {
        let line = QuatiFileLine {
            r#type: Some("file".into()),
            rel_path: Some("a.txt".into()),
            full_name: None,
            hash: Some("abc".into()),
            excerpt: Some("hello".into()),
            excerpt_status: Some("EXCERPT_OK".into()),
        };
        assert!(matches!(evaluate_line(line), LineOutcome::Accepted(_)));
    }

    #[test]
    fn skips_bad_excerpt_status() {
        let line = QuatiFileLine {
            r#type: Some("file".into()),
            rel_path: Some("a.txt".into()),
            full_name: None,
            hash: None,
            excerpt: Some("hello".into()),
            excerpt_status: Some("".into()),
        };
        match evaluate_line(line) {
            LineOutcome::Skipped { reason } => {
                assert!(reason.contains("excerptStatus"));
            }
            _ => panic!("expected skip"),
        }
    }

    #[test]
    fn skips_meta() {
        let line = QuatiFileLine {
            r#type: Some("meta".into()),
            rel_path: None,
            full_name: None,
            hash: None,
            excerpt: None,
            excerpt_status: None,
        };
        assert!(matches!(
            evaluate_line(line),
            LineOutcome::Skipped { reason: "meta" }
        ));
    }

    #[test]
    fn malformed_json_does_not_panic() {
        let input = "{not json}\n{\"type\":\"file\",\"relPath\":\"x\",\"excerpt\":\"y\",\"excerptStatus\":\"EXCERPT_OK\"}\n";
        let mut err = Vec::new();
        let recs: Vec<_> = iter_jsonl(input.as_bytes(), &mut err).collect();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].path, "x");
        let err_s = String::from_utf8_lossy(&err);
        assert!(err_s.contains("malformed"));
    }

    #[test]
    fn oversized_record_is_skipped_without_aborting_later_rows() {
        let max = 80usize;
        let huge = "A".repeat(max + 8);
        let input = format!(
            "{{\"type\":\"file\",\"relPath\":\"big\",\"excerpt\":\"{huge}\",\"excerptStatus\":\"EXCERPT_OK\"}}\n{{\"type\":\"file\",\"relPath\":\"ok\",\"excerpt\":\"y\",\"excerptStatus\":\"EXCERPT_OK\"}}\n"
        );
        let mut err = Vec::new();
        let recs: Vec<_> = iter_jsonl_limited(input.as_bytes(), &mut err, max).collect();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].path, "ok");
        let err_s = String::from_utf8_lossy(&err);
        assert!(err_s.contains("record too large"));
    }

    #[test]
    fn record_at_exact_limit_is_accepted() {
        let excerpt = "hello";
        let line = format!(
            "{{\"type\":\"file\",\"relPath\":\"x\",\"excerpt\":\"{excerpt}\",\"excerptStatus\":\"EXCERPT_OK\"}}\n"
        );
        let max = line.len();
        let mut err = Vec::new();
        let recs: Vec<_> = iter_jsonl_limited(line.as_bytes(), &mut err, max).collect();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].path, "x");
        assert!(err.is_empty());
    }
}
