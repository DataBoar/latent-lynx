# Model weights (air-gap)

Latent Lynx **does not** download weights at runtime.

## Supported models (feature `candle`)

The registry (`src/embed.rs`, `KNOWN_MODELS`) lists three bundles. Each bundle lives in its own directory with three files:

```text
<model-dir>/
  model.safetensors      # weights (SHA-256 pinned in KNOWN_MODELS)
  tokenizer.json         # tokenizer (SHA-256 pinned)
  config.json            # model config (SHA-256 pinned)
```

No model is recommended for pt-BR: in retrieval suite v2 no candidate passed the selection rule ([latent-lynx#88](https://github.com/DataBoar/latent-lynx/issues/88)). The measured table is in the main [README](../README.md).

### 1. `candle-minilm-l6-v2` — baseline, default embedder

| Field | Value |
|---|---|
| HF repo / revision | `sentence-transformers/all-MiniLM-L6-v2` / `main` |
| License | Apache-2.0 |
| `model.safetensors` SHA-256 | `53aa51172d142c89d9012cce15ae4d6cc0ca6895895114379cacb4fab128d9db` |
| `tokenizer.json` SHA-256 | `be50c3628f2bf5bb5e3a7f17b1f74611b2561a3a27eeab05e5aa30f411572037` |
| `config.json` SHA-256 | `953f9c0d463486b10a6871cc2fd59f223b2c70184f49815e7efbcab5d8908b41` |
| Max tokens (truncation) | 128 |
| `query_prefix` | *(empty)* |
| `passage_prefix` | *(empty)* |

**Usage:**

```bash
cargo run --features candle -- \
  --embedder candle \
  --model-dir /path/to/all-MiniLM-L6-v2 \
  --input fixtures/sample.jsonl
```

### 2. `candle-paraphrase-multilingual-minilm-l12-v2` — multilingual L12

| Field | Value |
|---|---|
| HF repo / revision | `sentence-transformers/paraphrase-multilingual-MiniLM-L12-v2` / `e8f8c211226b894fcb81acc59f3b34ba3efd5f42` |
| License | Apache-2.0 |
| `model.safetensors` SHA-256 | `eaa086f0ffee582aeb45b36e34cdd1fe2d6de2bef61f8a559a1bbc9bd955917b` |
| `tokenizer.json` SHA-256 | `2c3387be76557bd40970cec13153b3bbf80407865484b209e655e5e4729076b8` |
| `config.json` SHA-256 | `6300193cb75e01cf80c96decef7187dfb33094d97cc1490b7ead6ff134476e4e` |
| Max tokens (truncation) | 128 |
| `query_prefix` | *(empty)* |
| `passage_prefix` | *(empty)* |

### 3. `candle-multilingual-e5-small` — multilingual e5

| Field | Value |
|---|---|
| HF repo / revision | `intfloat/multilingual-e5-small` / `614241f622f53c4eeff9890bdc4f31cfecc418b3` |
| License | MIT |
| `model.safetensors` SHA-256 | `1a55775f53449dac10a2bcbc312469fac40b96d53198c407081a831f81c98477` |
| `tokenizer.json` SHA-256 | `0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39` |
| `config.json` SHA-256 | `69137736cab8b8903a07fe8afaafdda25aac55415a12a55d1bffa9f581abf959` |
| Max tokens (truncation) | 512 |
| `query_prefix` | `query: ` |
| `passage_prefix` | `passage: ` |

**Note:** the e5 model applies different prefixes for query vs passage (document). The embedder automatically prepends `query: ` in `--query` mode and `passage: ` during indexing. L6 and L12 use no prefixes.

### How to obtain bundles (offline)

1. Download the three files from the Hugging Face Hub at the revision listed above.
2. Place them in a local directory (e.g. `models/candle-multilingual-e5-small/`).
3. Point the CLI at that directory:

```bash
cargo run --features candle -- \
  --embedder candle \
  --model-dir /absolute/path/to/bundle \
  --input fixtures/sample.jsonl
```

The SHA-256 of each file is verified at load time. `CandleEmbedder::load` fails closed if any hash diverges from the registry.

## Integrity pin (`model.safetensors`)

The SHA-256 of `model.safetensors` identifies the bundle in the registry. `CandleEmbedder::load` fails closed if the hash diverges.

## Parity test (sentence-transformers)

Fixture: `tests/fixtures/minilm_parity/parity_ref.json` (generated offline).

```bash
export LYNX_MODEL_DIR=/absolute/path/to/all-MiniLM-L6-v2
cargo test --features candle minilm_parity
```

Regenerate reference (offline, ST installed):

```bash
python3 scripts/gen_minilm_parity_ref.py
```

## CPU benchmark (smoke)

With `LYNX_MODEL_DIR` set, `minilm_embed_batch_cpu_benchmark_smoke` prints ms/text to test output.

## E2E smoke (Quati JSONL → index → query)

Proves the full pipe with real MiniLM:

```bash
export LYNX_MODEL_DIR=/absolute/path/to/all-MiniLM-L6-v2
cargo run --features candle -- \
  --embedder candle --model-dir "$LYNX_MODEL_DIR" \
  --input fixtures/sample.jsonl --db /tmp/lynx-e2e.db
cargo run --features candle -- \
  --embedder candle --model-dir "$LYNX_MODEL_DIR" \
  --db /tmp/lynx-e2e.db --query "hello lynx sample" --top-k 2
# first hit path should be "a.txt" with lower distance than the second
```

Integration test (same weights path via env):

```bash
cargo test --features candle quati_candle_e2e
```

## Do not commit

`*.safetensors` / `*.onnx` / `*.gguf` are gitignored (see root `.gitignore`). `tokenizer.json` / `config.json` stay with the operator bundle beside the weights (not redistributed in git).

## Consumer note (Data Boar DL)

Rust/candle embeddings are **not** bit-identical to Python `sentence-transformers` at float epsilon, but parity is proven vs ST for the same weights (see fixture). Downstream classifiers (e.g. [data-boar#2024](https://github.com/DataBoar/data-boar/issues/2024)) need **retrain + parity** on the Rust encoder — not plug-and-play.