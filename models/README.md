# Model weights (air-gap)

Latent Lynx **does not** download weights at runtime.

## Expected layout (feature `candle`)

```text
models/all-MiniLM-L6-v2/
  model.safetensors
  tokenizer.json
  config.json
```

Point the CLI at the directory:

```bash
cargo run --features candle -- --embedder candle --model-dir models/all-MiniLM-L6-v2 --input fixtures/sample.jsonl
```

## Scaffold note

Default builds use **`MockEmbedder`** (deterministic SHA-256 → 384-d). The `candle` feature compiles the MiniLM path; the forward pass lands in a follow-up once weights are bundled via release/operator copy.

## Do not commit

`*.safetensors` / `*.onnx` / `*.gguf` are gitignored (see root `.gitignore`).
