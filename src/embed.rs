//! Embeddings: mock determinístico (default) + candle feature-gated (air-gap).

use crate::input::EMBEDDING_DIM;
use sha2::{Digest, Sha256};
use std::path::Path;

/// SHA-256 of `model.safetensors` for `sentence-transformers/all-MiniLM-L6-v2` (operator bundle).
pub const MINILM_SAFETENSORS_SHA256: &str =
    "53aa51172d142c89d9012cce15ae4d6cc0ca6895895114379cacb4fab128d9db";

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
        "mock" => {
            eprintln!(
                "lynx: WARN embedder=mock is a test tool (deterministic, not semantic search)"
            );
            Ok(Box::new(MockEmbedder))
        }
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
    use std::path::PathBuf;

    fn require_file(dir: &Path, name: &str) -> Result<PathBuf, String> {
        let p = dir.join(name);
        if !p.is_file() {
            return Err(format!(
                "missing {} — place all-MiniLM-L6-v2 files locally; no network fetch",
                p.display()
            ));
        }
        Ok(p)
    }

    fn verify_bytes_sha256(bytes: &[u8], path: &Path, expected_hex: &str) -> Result<(), String> {
        let got = hex::encode(Sha256::digest(bytes));
        if got != expected_hex {
            return Err(format!(
                "sha256 mismatch for {}: expected {expected_hex}, got {got}",
                path.display()
            ));
        }
        Ok(())
    }
    use candle_core::{DType, Device, Tensor};
    use candle_nn::VarBuilder;
    use candle_transformers::models::bert::{BertModel, Config};
    use tokenizers::Tokenizer;

    pub struct CandleEmbedder {
        model: BertModel,
        tokenizer: Tokenizer,
        device: Device,
    }

    impl CandleEmbedder {
        pub fn load(model_dir: &Path) -> Result<Self, String> {
            if !model_dir.is_dir() {
                return Err(format!(
                    "model-dir not a directory: {} (bundle safetensors locally; see models/README.md)",
                    model_dir.display()
                ));
            }

            let weights = require_file(model_dir, "model.safetensors")?;
            let tokenizer_path = require_file(model_dir, "tokenizer.json")?;
            let config_path = require_file(model_dir, "config.json")?;

            let weight_bytes =
                std::fs::read(&weights).map_err(|e| format!("read {}: {e}", weights.display()))?;
            verify_bytes_sha256(&weight_bytes, &weights, MINILM_SAFETENSORS_SHA256)?;

            let config_str = std::fs::read_to_string(&config_path)
                .map_err(|e| format!("read {}: {e}", config_path.display()))?;
            let config: Config = serde_json::from_str(&config_str)
                .map_err(|e| format!("parse {}: {e}", config_path.display()))?;

            let tokenizer = Tokenizer::from_file(tokenizer_path.to_string_lossy().as_ref())
                .map_err(|e| format!("load tokenizer.json: {e}"))?;

            let device = Device::Cpu;
            let vb = VarBuilder::from_buffered_safetensors(weight_bytes, DType::F32, &device)
                .map_err(|e| format!("load safetensors: {e}"))?;
            let model =
                BertModel::load(vb, &config).map_err(|e| format!("BertModel::load: {e}"))?;

            Ok(Self {
                model,
                tokenizer,
                device,
            })
        }

        fn mean_pool_l2_normalize(
            hidden: &Tensor,
            attention_mask: &Tensor,
        ) -> Result<Vec<f32>, String> {
            let mask = attention_mask
                .to_dtype(DType::F32)
                .map_err(|e| format!("mask dtype: {e}"))?;
            // [batch, seq, 1]
            let mask_exp = mask
                .unsqueeze(2)
                .map_err(|e| format!("mask unsqueeze: {e}"))?;
            let masked = hidden
                .broadcast_mul(&mask_exp)
                .map_err(|e| format!("mask mul: {e}"))?;
            let summed = masked.sum(1).map_err(|e| format!("sum seq: {e}"))?;
            let mask_sum = mask
                .sum_keepdim(1)
                .map_err(|e| format!("mask sum: {e}"))?
                .clamp(1e-9, f32::MAX)
                .map_err(|e| format!("mask clamp: {e}"))?;
            let mean = summed
                .broadcast_div(&mask_sum)
                .map_err(|e| format!("mean pool: {e}"))?;
            let mean = mean.squeeze(0).map_err(|e| format!("squeeze batch: {e}"))?;
            let norm = mean
                .sqr()
                .map_err(|e| format!("sqr: {e}"))?
                .sum_keepdim(0)
                .map_err(|e| format!("norm sum: {e}"))?
                .sqrt()
                .map_err(|e| format!("sqrt: {e}"))?
                .clamp(1e-12, f32::MAX)
                .map_err(|e| format!("norm clamp: {e}"))?;
            let out = mean
                .broadcast_div(&norm)
                .map_err(|e| format!("l2 norm: {e}"))?;
            let out = out.to_vec1::<f32>().map_err(|e| format!("to_vec1: {e}"))?;
            if out.len() != EMBEDDING_DIM {
                return Err(format!(
                    "embedding dim {} != expected {}",
                    out.len(),
                    EMBEDDING_DIM
                ));
            }
            Ok(out)
        }
    }

    impl Embedder for CandleEmbedder {
        fn name(&self) -> &'static str {
            "candle-minilm-l6-v2"
        }

        fn embed(&self, text: &str) -> Result<Vec<f32>, String> {
            let encoding = self
                .tokenizer
                .encode(text, true)
                .map_err(|e| format!("tokenize: {e}"))?;
            let ids: Vec<u32> = encoding.get_ids().to_vec();
            let type_ids: Vec<u32> = encoding.get_type_ids().to_vec();
            let mask: Vec<u32> = encoding.get_attention_mask().to_vec();
            if ids.is_empty() {
                return Err("tokenize: empty input".into());
            }
            if mask.len() != ids.len() {
                return Err(format!(
                    "tokenize: attention_mask len {} != ids len {}",
                    mask.len(),
                    ids.len()
                ));
            }

            let input_ids = Tensor::new(ids.as_slice(), &self.device)
                .map_err(|e| format!("input_ids tensor: {e}"))?
                .unsqueeze(0)
                .map_err(|e| format!("input_ids batch: {e}"))?;
            let token_type_ids = Tensor::new(type_ids.as_slice(), &self.device)
                .map_err(|e| format!("token_type_ids tensor: {e}"))?
                .unsqueeze(0)
                .map_err(|e| format!("token_type_ids batch: {e}"))?;
            let attention_mask = Tensor::new(mask.as_slice(), &self.device)
                .map_err(|e| format!("attention_mask tensor: {e}"))?
                .unsqueeze(0)
                .map_err(|e| format!("attention_mask batch: {e}"))?;

            let hidden = self
                .model
                .forward(&input_ids, &token_type_ids, Some(&attention_mask))
                .map_err(|e| format!("bert forward: {e}"))?;

            Self::mean_pool_l2_normalize(&hidden, &attention_mask)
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

    #[cfg(feature = "candle")]
    #[test]
    fn candle_load_fails_without_weights() {
        let dir = tempfile::tempdir().expect("tempdir");
        let err = match make_embedder("candle", Some(dir.path())) {
            Ok(_) => panic!("expected load to fail without weights"),
            Err(e) => e,
        };
        assert!(err.contains("missing"), "unexpected: {err}");
    }

    // D1.4-3: empty string embedder is rejected
    #[test]
    fn empty_embedder_is_rejected() {
        match make_embedder("", None) {
            Ok(_) => panic!("expected error for empty embedder"),
            Err(err) => assert!(
                err.contains("unknown embedder ''"),
                "unexpected error: {err}"
            ),
        }
    }

    // D1.4-4: mock embedder works and returns correct name
    #[test]
    fn mock_embedder_works() {
        let embedder = make_embedder("mock", None).expect("mock embedder should work");
        assert_eq!(embedder.name(), "mock-sha256-384");
    }

    // D1.4-5: candle embedder without feature fails with requires --features candle
    #[cfg(not(feature = "candle"))]
    #[test]
    fn candle_embedder_without_feature_requires_features() {
        match make_embedder("candle", None) {
            Ok(_) => panic!("expected error without feature"),
            Err(err1) => assert!(
                err1.contains("requires building with"),
                "unexpected error: {err1}"
            ),
        }
        match make_embedder("candle", Some(std::path::Path::new("/tmp"))) {
            Ok(_) => panic!("expected error without feature"),
            Err(err2) => assert!(
                err2.contains("requires building with"),
                "unexpected error: {err2}"
            ),
        }
    }

    // D1.4-6: candle embedder with feature but no model_dir fails with requires --model-dir
    #[cfg(feature = "candle")]
    #[test]
    fn candle_embedder_without_model_dir_fails() {
        match make_embedder("candle", None) {
            Ok(_) => panic!("expected error without model_dir"),
            Err(err) => assert!(
                err.contains("requires --model-dir"),
                "unexpected error: {err}"
            ),
        }
    }

    #[cfg(feature = "candle")]
    #[test]
    fn candle_embedder_with_empty_model_dir_fails() {
        let dir = tempfile::tempdir().expect("tempdir");
        match make_embedder("candle", Some(dir.path())) {
            Ok(_) => panic!("expected error with empty model_dir"),
            Err(err) => assert!(err.contains("missing"), "unexpected error: {err}"),
        }
        // Verify the directory is still empty (no files created)
        let entries = std::fs::read_dir(dir.path()).expect("read dir");
        assert!(entries.count() == 0, "model_dir should remain empty");
    }
}
