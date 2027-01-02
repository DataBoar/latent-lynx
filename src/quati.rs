//! Quirky Quati JSONL adapter — optional, not the core ingest contract (issue #2).

use crate::input::{AcceptedRecord, LineOutcome};
use serde::Deserialize;

/// File-inventory line from Quati (camelCase fields).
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

/// Evaluate a deserialized Quati line. `EXCERPT_OK` is an adapter rule, not a core one.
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
        corpus: None,
        source: None,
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
}
