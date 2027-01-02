# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed

- **`--query` with e5 used the wrong prefix.** The CLI embedded the query as `passage: `. It now uses `query: `, as documented and as measured by the retrieval suite. L6 and L12 have no prefix and do not change. Existing indexes stay valid.
- **Interrupted index run:** it no longer leaves a half-written index. The whole run is one transaction (ADR-0011).
- **Read error in the middle of the input:** it is now fatal (`read input: …`, exit 1, nothing stored). Before, the truncated index was reported as complete.
- **`source_fingerprint`** covers the whole index, not only the records of the last run.
- **`--query` on a missing `--db`** no longer creates the file. Message and exit code do not change.
- **`generate-sbom.sh`** refuses a local path left in the SBOM in percent-encoded form, an empty `--out-dir`, and a `../` that crosses a symlink.
- **`generate-sbom.sh --release-binary`** fails when the binary cannot be hashed. Before, it wrote an SBOM without the digest and exited 0.

### Changed

- Index schema 2: new nullable columns only. Indexing upgrades an older index in place, in the same transaction as the run; querying or a refused run never changes it. Contract 1.0.0 output does not change.
- A JSONL field with the wrong type is still skipped, but the message no longer quotes its value, which may be personal data.

### Dependencies

- `rusqlite` 0.41 → 0.44 (bundled SQLite 3.54.1 → 3.55.0). The index format does not change.

### Security

- `path`/`id` longer than 4096 bytes or with control characters is skipped with a message (ADR-0012). Absolute paths and `..` stay valid: the field is an opaque identifier.
- `tokenizer.json` is loaded from the same bytes whose SHA-256 was checked.
- An index written by a newer schema is refused (`index_schema_unsupported`).

### Added

- **Contract 2.0.0 (`lynx_context_hits`)**, opt-in with `--contract 2.0.0`: one namespace per index, filters (`--corpus`, `--source`, `--path-prefix`), provenance, reproducible order and a hard budget in UTF-8 bytes (ADR-0013). Token budgets are refused until a counting profile is pinned.
- **Model registry** (`KNOWN_MODELS`): three bundles pinned by `model.safetensors` SHA-256 — `candle-minilm-l6-v2`, `candle-paraphrase-multilingual-minilm-l12-v2`, `candle-multilingual-e5-small`. Tokenizer and config hashes also pinned.
- **Embedder loading** (`CandleEmbedder::load`): 5-step verification — directory exists, three files present, weights SHA-256 in registry, tokenizer/config hashes match, then load with explicit truncation (`max_tokens` per model).
- **Prefixes per model**: e5 uses `query: ` for `--query` and `passage: ` for indexing; L6 and L12 use no prefixes.
- **`embed_query` trait method**: separate from `embed`; e5 applies `query_prefix`, L6/L12 return same vector.
- **Retrieval suite** (M5.1, replaced by version 2 in M5.3): 200 fictional records (140 pt-BR, 60 en) and 120 queries, 40 per slice (pt-pt, en-pt, en-en), including the 4 queries of issue #56. Answer key checked blind before any model ran. Metrics: recall@1, recall@5, mrr@10. Selection rule fixed before measurement.
- **Index guard** (`check_index_writable`): runs in `run_index` before first upsert; 5-case decision table with exact messages; no bypass flag. Rejects model/hash mismatch; accepts v0.1.0 indexes (NULL hash + same name) and upgrades them.
- **Manifest hash**: non-NULL `embed_weights_sha256` written for all candle embedders; v0.1.0 compat path accepts NULL hash + same name.
- **Documentation**: `README.md` caveats 1–3 (registry, retrieval suite, measured table), `models/README.md` (3 bundles, revisions, SHA-256, licenses, e5 prefixes, offline acquisition), `docs/ops/QUERY_AND_INDEX_MANIFEST.md` (ids, non-null hash, index guard, `--allow-stale-index` only on query).

### Changed

- **Default embedder unchanged**: `candle-minilm-l6-v2` remains the default (`embedder=candle` without `--model-dir` still fails closed). The e5-small is available via `--model-dir`.
- **Selection rule outcome** (suite v2): no candidate passed, `escolhido: null`. mrr@10 in pt-pt / en-pt / en-en: L6 0.0358 / 0.0915 / 0.6283, L12 0.2900 / 0.4103 / 0.2378, e5 0.2536 / 0.1317 / 0.4333. L12 loses 0.390 in en-en; e5 gains only 0.040 in en-pt and loses 0.195 in en-en. Neither puts the 4 queries of issue #56 in the top 3.
- **README for pt-BR**: recommends no model and shows the measured table. The earlier e5 recommendation came from suite v1, whose numbers were wrong (#60, #88).
- **Known gaps stated**: truncation above 128/512 tokens and mean-pooling L2 NOT verified against official `modules.json`.

### Known limitations (updated)

- Truncation (128 tokens L6/L12, 512 e5) and pooling NOT checked against official `sentence-transformers` `modules.json`. The operator must validate before production use.

## [0.1.0] - 2026-12-08

### Added

Retrieval local e air-gapped de excertos. O binário lê JSONL source-agnostic (`excerpt` + `id`/`path`; o inventário do Quirky Quati entra por adapter opcional), gera embeddings e consulta um store vetorial local (`sqlite-vec`). Índice stale falha fechado.

Embeddings MiniLM (`all-MiniLM-L6-v2`) via `candle`, com pesos pinados por SHA-256, atrás de `--features candle` e `--model-dir`. Sem download de pesos em runtime.

Retrieve-only: não gera texto, não é LLM, não é agente.

### Known limitations

- O embedder default é `candle` (MiniLM real, feature `candle` e `--model-dir`). Sem `--model-dir` (ou sem a feature), a CLI falha fechado com `lynx: fatal: embedder=candle requires --model-dir` (ou `--features candle`). O `mock` só roda com `--embedder mock`, para testes.
- Os pesos não vão no git (`models/README.md`; `*.safetensors` está no `.gitignore`). Redistribuição do MiniLM: Apache-2.0, a conferir no bundle.
- Paridade com `sentence-transformers` medida em 1 canário (~1.3e-7 abs, tolerância de cosseno ≥ 0.999). Não é suíte de qualidade de retrieval.
- Benchmark de CPU é smoke (3 textos), não carga.
- **O binário da Release é compilado com `--features candle` e faz busca semântica real. Os pesos não vêm na Release nem são baixados: o operador os põe no `--model-dir`, e o hash é conferido.**
- Fora deste corte: ingest de finding-set e o glue de handshake (#25); scripts de SBOM/proveniência (#21, fase 2 — o ADR dessa frente continua Proposed); Squirrel como consumidor (#20, só a avaliação).