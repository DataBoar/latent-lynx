//! Embeddings: mock determinístico (default) + candle feature-gated (air-gap).
//!
//! Model registry (M5.1): KnownModel, KNOWN_MODELS, and embedder loading with sha256 verification.

use crate::input::EMBEDDING_DIM;
use sha2::{Digest, Sha256};
use std::path::Path;

/// SHA-256 of `model.safetensors` for `sentence-transformers/all-MiniLM-L6-v2` (operator bundle).
pub const MINILM_SAFETENSORS_SHA256: &str =
    "53aa51172d142c89d9012cce15ae4d6cc0ca6895895114379cacb4fab128d9db";

/// Known model entry in the registry.
#[derive(Debug, Clone, PartialEq)]
pub struct KnownModel {
    pub id: &'static str,
    pub hf_repo: &'static str,
    pub hf_revision: &'static str,
    pub safetensors_sha256: &'static str,
    pub tokenizer_sha256: &'static str,
    pub config_sha256: &'static str,
    pub max_tokens: usize,
    pub query_prefix: &'static str,
    pub passage_prefix: &'static str,
}

/// Registry of known models (M5.1).
pub const KNOWN_MODELS: &[KnownModel] = &[
    KnownModel {
        id: "candle-minilm-l6-v2",
        hf_repo: "sentence-transformers/all-MiniLM-L6-v2",
        hf_revision: "main",
        safetensors_sha256: "53aa51172d142c89d9012cce15ae4d6cc0ca6895895114379cacb4fab128d9db",
        tokenizer_sha256: "be50c3628f2bf5bb5e3a7f17b1f74611b2561a3a27eeab05e5aa30f411572037",
        config_sha256: "953f9c0d463486b10a6871cc2fd59f223b2c70184f49815e7efbcab5d8908b41",
        max_tokens: 128,
        query_prefix: "",
        passage_prefix: "",
    },
    KnownModel {
        id: "candle-paraphrase-multilingual-minilm-l12-v2",
        hf_repo: "sentence-transformers/paraphrase-multilingual-MiniLM-L12-v2",
        hf_revision: "e8f8c211226b894fcb81acc59f3b34ba3efd5f42",
        safetensors_sha256: "eaa086f0ffee582aeb45b36e34cdd1fe2d6de2bef61f8a559a1bbc9bd955917b",
        tokenizer_sha256: "2c3387be76557bd40970cec13153b3bbf80407865484b209e655e5e4729076b8",
        config_sha256: "6300193cb75e01cf80c96decef7187dfb33094d97cc1490b7ead6ff134476e4e",
        max_tokens: 128,
        query_prefix: "",
        passage_prefix: "",
    },
    KnownModel {
        id: "candle-multilingual-e5-small",
        hf_repo: "intfloat/multilingual-e5-small",
        hf_revision: "614241f622f53c4eeff9890bdc4f31cfecc418b3",
        safetensors_sha256: "1a55775f53449dac10a2bcbc312469fac40b96d53198c407081a831f81c98477",
        tokenizer_sha256: "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39",
        config_sha256: "69137736cab8b8903a07fe8afaafdda25aac55415a12a55d1bffa9f581abf959",
        max_tokens: 512,
        query_prefix: "query: ",
        passage_prefix: "passage: ",
    },
];

/// Lookup a model by its safetensors sha256.
pub fn known_model_by_safetensors_sha256(sha: &str) -> Option<&'static KnownModel> {
    KNOWN_MODELS.iter().find(|m| m.safetensors_sha256 == sha)
}

/// Apply prefix to text (pure function, testable without weights).
pub fn prefixed(prefix: &str, text: &str) -> String {
    if prefix.is_empty() {
        text.to_string()
    } else {
        format!("{}{}", prefix, text)
    }
}

/// Produtor de vetores 384-d. Determinístico: mesmo texto → mesmo vetor.
pub trait Embedder {
    /// Document/passage (index mode). Applies passage_prefix.
    fn embed(&self, text: &str) -> Result<Vec<f32>, String>;
    /// Query (--query mode). Applies query_prefix.
    fn embed_query(&self, text: &str) -> Result<Vec<f32>, String>;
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

    fn embed_query(&self, text: &str) -> Result<Vec<f32>, String> {
        // Mock returns same vector for both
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
                "missing {} — place a known model bundle locally; no network fetch",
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
        known: &'static KnownModel,
    }

    impl CandleEmbedder {
        pub fn load(model_dir: &Path) -> Result<Self, String> {
            if !model_dir.is_dir() {
                return Err(format!(
                    "model-dir not a directory: {} (bundle safetensors locally; see models/README.md)",
                    model_dir.display()
                ));
            }

            let weights_path = require_file(model_dir, "model.safetensors")?;
            let tokenizer_path = require_file(model_dir, "tokenizer.json")?;
            let config_path = require_file(model_dir, "config.json")?;

            let weight_bytes = std::fs::read(&weights_path)
                .map_err(|e| format!("read {}: {e}", weights_path.display()))?;

            // Identify model by safetensors sha256
            let weight_sha = hex::encode(Sha256::digest(&weight_bytes));
            let known = known_model_by_safetensors_sha256(&weight_sha).ok_or_else(|| {
                format!(
                    "unknown model bundle: model.safetensors sha256={} is not in the registry (see models/README.md)",
                    weight_sha
                )
            })?;

            // Verify tokenizer and config sha256
            let tokenizer_bytes = std::fs::read(&tokenizer_path)
                .map_err(|e| format!("read {}: {e}", tokenizer_path.display()))?;
            verify_bytes_sha256(&tokenizer_bytes, &tokenizer_path, known.tokenizer_sha256)?;

            let config_bytes = std::fs::read(&config_path)
                .map_err(|e| format!("read {}: {e}", config_path.display()))?;
            verify_bytes_sha256(&config_bytes, &config_path, known.config_sha256)?;

            let config_str =
                String::from_utf8(config_bytes).map_err(|e| format!("config not utf8: {e}"))?;
            let config: Config = serde_json::from_str(&config_str)
                .map_err(|e| format!("parse {}: {e}", config_path.display()))?;

            // Load tokenizer with truncation
            let mut tokenizer = Tokenizer::from_file(tokenizer_path.to_string_lossy().as_ref())
                .map_err(|e| format!("load tokenizer.json: {e}"))?;
            tokenizer
                .with_truncation(Some(tokenizers::TruncationParams {
                    max_length: known.max_tokens,
                    ..Default::default()
                }))
                .map_err(|e| format!("set truncation: {e}"))?;

            let device = Device::Cpu;
            let vb = VarBuilder::from_buffered_safetensors(weight_bytes, DType::F32, &device)
                .map_err(|e| format!("load safetensors: {e}"))?;
            let model =
                BertModel::load(vb, &config).map_err(|e| format!("BertModel::load: {e}"))?;

            Ok(Self {
                model,
                tokenizer,
                device,
                known,
            })
        }

        fn mean_pool_l2_normalize(
            hidden: &Tensor,
            attention_mask: &Tensor,
        ) -> Result<Vec<f32>, String> {
            let mask = attention_mask
                .to_dtype(DType::F32)
                .map_err(|e| format!("mask dtype: {e}"))?;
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
            self.known.id
        }

        fn weights_sha256(&self) -> Option<&str> {
            Some(self.known.safetensors_sha256)
        }

        fn embed(&self, text: &str) -> Result<Vec<f32>, String> {
            let text = prefixed(self.known.passage_prefix, text);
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

        fn embed_query(&self, text: &str) -> Result<Vec<f32>, String> {
            let text = prefixed(self.known.query_prefix, text);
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
        let entries = std::fs::read_dir(dir.path()).expect("read dir");
        assert!(entries.count() == 0, "model_dir should remain empty");
    }

    // M5.1: KnownModel registry tests
    #[test]
    fn known_model_registry_constants() {
        // ids unique
        let mut ids = std::collections::HashSet::new();
        for m in KNOWN_MODELS {
            assert!(ids.insert(m.id), "duplicate id: {}", m.id);
        }

        // three sha256 per line, 64 hex lowercase, unique across registry
        let mut all_shas = std::collections::HashSet::new();
        for m in KNOWN_MODELS {
            assert_eq!(
                m.safetensors_sha256.len(),
                64,
                "safetensors_sha256 not 64 chars: {}",
                m.id
            );
            assert_eq!(
                m.tokenizer_sha256.len(),
                64,
                "tokenizer_sha256 not 64 chars: {}",
                m.id
            );
            assert_eq!(
                m.config_sha256.len(),
                64,
                "config_sha256 not 64 chars: {}",
                m.id
            );
            // Check that all chars are valid lowercase hex (0-9, a-f)
            let is_lowercase_hex = |s: &str| s.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
            assert!(
                is_lowercase_hex(m.safetensors_sha256),
                "safetensors_sha256 not lowercase hex: {}",
                m.id
            );
            assert!(
                is_lowercase_hex(m.tokenizer_sha256),
                "tokenizer_sha256 not lowercase hex: {}",
                m.id
            );
            assert!(
                is_lowercase_hex(m.config_sha256),
                "config_sha256 not lowercase hex: {}",
                m.id
            );
            assert!(
                all_shas.insert(m.safetensors_sha256),
                "duplicate safetensors_sha256"
            );
            assert!(
                all_shas.insert(m.tokenizer_sha256),
                "duplicate tokenizer_sha256"
            );
            assert!(all_shas.insert(m.config_sha256), "duplicate config_sha256");
        }

        // L6 line has correct id and safetensors_sha256
        let l6 = KNOWN_MODELS
            .iter()
            .find(|m| m.id == "candle-minilm-l6-v2")
            .expect("L6 not in registry");
        assert_eq!(l6.id, "candle-minilm-l6-v2");
        assert_eq!(l6.safetensors_sha256, MINILM_SAFETENSORS_SHA256);

        // max_tokens in range
        for m in KNOWN_MODELS {
            assert!(
                m.max_tokens > 0 && m.max_tokens <= 512,
                "max_tokens out of range for {}: {}",
                m.id,
                m.max_tokens
            );
        }

        // non-empty prefixes only on e5
        for m in KNOWN_MODELS {
            let has_prefix = !m.query_prefix.is_empty() || !m.passage_prefix.is_empty();
            if m.id == "candle-multilingual-e5-small" {
                assert!(has_prefix, "e5 should have prefixes");
            } else {
                assert!(
                    !has_prefix,
                    "only e5 should have prefixes, but {} has",
                    m.id
                );
            }
        }

        // known_model_by_safetensors_sha256 finds each line
        for m in KNOWN_MODELS {
            let found = known_model_by_safetensors_sha256(m.safetensors_sha256);
            assert_eq!(
                found.map(|f| f.id),
                Some(m.id),
                "lookup failed for {}",
                m.id
            );
        }
        // unknown sha returns None
        assert!(known_model_by_safetensors_sha256(
            "0000000000000000000000000000000000000000000000000000000000000000"
        )
        .is_none());
    }

    #[test]
    fn prefixed_function() {
        assert_eq!(prefixed("query: ", "x"), "query: x");
        assert_eq!(prefixed("", "x"), "x");
    }

    #[test]
    fn mock_embedder_embed_query() {
        let embedder = MockEmbedder;
        let v1 = embedder.embed("test").expect("embed");
        let v2 = embedder.embed_query("test").expect("embed_query");
        assert_eq!(
            v1, v2,
            "MockEmbedder embed and embed_query should return same vector"
        );
    }
}
