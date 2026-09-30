//! Embeddings: mock determinístico (default) + candle feature-gated (air-gap).

use crate::input::EMBEDDING_DIM;
use sha2::{Digest, Sha256};
use std::path::Path;

/// Produtor de vetores 384-d. Determinístico: mesmo texto → mesmo vetor.
pub trait Embedder {
    fn embed(&self, text: &str) -> Result<Vec<f32>, String>;
    fn name(&self) -> &'static str;
    /// SHA-256 of on-disk weights when the embedder loads a pinned bundle (candle); `None` for mock.
    fn weights_sha256(&self) -> Option<&str> {
        None
    }
}

/// Mock: hash SHA-256 do texto → 384 floats em [-1, 1].
/// **Não é o modelo MiniLM** — só para scaffold/testes sem pesos.
pub struct MockEmbedder;

impl Embedder for MockEmbedder {
    fn name(&self) -> &'static str {
        "mock-sha256-384"
    }

    fn embed(&self, text: &str) -> Result<Vec<f32>, String> {
        Ok(mock_vector(text))
    }
}

pub fn mock_vector(text: &str) -> Vec<f32> {
    let mut out = Vec::with_capacity(EMBEDDING_DIM);
    let mut seed = Sha256::digest(text.as_bytes()).to_vec();
    while out.len() < EMBEDDING_DIM {
        let digest = Sha256::digest(&seed);
        for chunk in digest.as_chunks::<4>().0 {
            if out.len() >= EMBEDDING_DIM {
                break;
            }
            let n = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            // Map to [-1, 1]
            let v = (n as f32 / u32::MAX as f32) * 2.0 - 1.0;
            out.push(v);
        }
        seed = digest.to_vec();
    }
    out
}

/// Constrói o embedder pedido. `candle` exige feature + `--model-dir` com pesos locais.
pub fn make_embedder(kind: &str, model_dir: Option<&Path>) -> Result<Box<dyn Embedder>, String> {
    match kind {
        "mock" | "" => Ok(Box::new(MockEmbedder)),
        "candle" => {
            #[cfg(feature = "candle")]
            {
                let dir = model_dir.ok_or_else(|| {
                    "embedder=candle requires --model-dir (air-gap: no silent download)".to_string()
                })?;
                Ok(Box::new(candle_embed::CandleEmbedder::load(dir)?))
            }
            #[cfg(not(feature = "candle"))]
            {
                let _ = model_dir;
                Err(
                    "embedder=candle requires building with `--features candle` (see models/README.md)"
                        .into(),
                )
            }
        }
        other => Err(format!("unknown embedder '{other}' (use mock|candle)")),
    }
}

#[cfg(feature = "candle")]
mod candle_embed {
    use super::*;
    use std::path::Path;

    /// Stub air-gap: valida que o diretório de pesos existe; implementação MiniLM completa
    /// chega num PR seguinte (safetensors + tokenizers locais). Enquanto isso, falha
    /// de forma explícita — **nunca** baixa do HuggingFace em runtime.
    pub struct CandleEmbedder {
        _model_dir: std::path::PathBuf,
    }

    impl CandleEmbedder {
        pub fn load(model_dir: &Path) -> Result<Self, String> {
            if !model_dir.is_dir() {
                return Err(format!(
                    "model-dir not a directory: {} (bundle safetensors locally; see models/README.md)",
                    model_dir.display()
                ));
            }
            // Presence check for expected weight file names (documentados em models/README.md).
            let marker = model_dir.join("model.safetensors");
            if !marker.is_file() {
                return Err(format!(
                    "missing {} — place all-MiniLM-L6-v2 safetensors here; no network fetch",
                    marker.display()
                ));
            }
            Err(
                "candle MiniLM forward pass not wired yet in this scaffold; weights found — next PR"
                    .into(),
            )
        }
    }

    impl Embedder for CandleEmbedder {
        fn name(&self) -> &'static str {
            "candle-minilm-l6-v2"
        }

        fn embed(&self, _text: &str) -> Result<Vec<f32>, String> {
            Err("CandleEmbedder::embed unreachable until forward pass lands".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_is_deterministic() {
        let a = mock_vector("same");
        let b = mock_vector("same");
        assert_eq!(a, b);
        assert_eq!(a.len(), EMBEDDING_DIM);
        let c = mock_vector("other");
        assert_ne!(a, c);
    }
}
