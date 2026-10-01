# Model weights (air-gap)

Latent Lynx **does not** download weights at runtime.

## Expected layout (feature `candle`)

```text
models/all-MiniLM-L6-v2/
  model.safetensors
  tokenizer.json
  config.json
```

Point the CLI at the directory (absolute path recommended in lab):

```bash
cargo run --features candle -- \
  --embedder candle \
  --model-dir /path/to/all-MiniLM-L6-v2 \
  --input fixtures/sample.jsonl
```

## Integrity pin (`model.safetensors`)

SHA-256 (operator bundle, Apache-2.0 `sentence-transformers/all-MiniLM-L6-v2`):

`53aa51172d142c89d9012cce15ae4d6cc0ca6895895114379cacb4fab128d9db`

`CandleEmbedder::load` fails closed if the hash diverges.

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

Proves the full pipe with real MiniLM (issue #24 dispatch **a**):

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
