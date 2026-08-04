//! Parse Quirky Quati `.jsonl` (campo `excerpt`) — fail-graceful, nunca panic.

use serde::Deserialize;
use std::io::{BufRead, Write};

/// Dimensão canônica do scaffold (all-MiniLM-L6-v2).
pub const EMBEDDING_DIM: usize = 384;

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

/// Lê JSONL linha a linha. Linha malformada → loga em `err` e pula (sem panic).
pub fn iter_jsonl<R: BufRead, E: Write>(
    reader: R,
    mut err: E,
) -> impl Iterator<Item = AcceptedRecord> {
    reader.lines().filter_map(move |line_res| {
        let line = match line_res {
            Ok(l) => l,
            Err(e) => {
                let _ = writeln!(err, "lynx: skip (io): {e}");
                return None;
            }
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return None;
        }
        let parsed: QuatiFileLine = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let _ = writeln!(err, "lynx: skip (malformed json): {e}");
                return None;
            }
        };
        match evaluate_line(parsed) {
            LineOutcome::Accepted(rec) => Some(rec),
            LineOutcome::Skipped { reason } => {
                let _ = writeln!(err, "lynx: skip ({reason})");
                None
            }
        }
    })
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
}
