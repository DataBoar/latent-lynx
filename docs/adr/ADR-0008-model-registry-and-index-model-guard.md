# ADR-0008 — Closed model registry, model identity in the index manifest, and no mixing of models in one store

- **Status:** Proposed
- **Date (UTC):** 2026-12-08
- **Authors:** arquiteto-senior (agent)
- **Deciders:** awaits the operator's ratification

## Status history

- **2026-12-08:** Proposed in the M5.1 design (`docs/desenho/M5.1.md`, latent-lynx#56).

## Context

The issue #56 measured the v0.1.0 binary on 393 short pt-BR texts: the mechanics were fine, but the English-only `all-MiniLM-L6-v2` gave scores between 0.45 and 0.50 with no separation. Two multilingual 384-dimension candidates exist (`paraphrase-multilingual-MiniLM-L12-v2` and `multilingual-e5-small`). Both are `model_type: bert` and load through the existing `BertModel` + `Tokenizer::from_file` path (tested on 2026-12-08 with candle 0.11.1 and tokenizers 0.23.2, `onig` only).

The code had three gaps:
- the integrity pin was one constant for the MiniLM-L6 weights, and `Embedder::name()` was a fixed string;
- `CandleEmbedder` never returned `weights_sha256()`, so every `candle` index stored a NULL hash and the query-time check could not tell two bundles apart;
- index mode never read the manifest. Indexing into an existing DB with another embedder mixed the vectors and then overwrote the manifest.

## Decision

1. **Closed registry.** `src/embed.rs` holds `KNOWN_MODELS`. Each row has an id, the HF repository and revision, the sha256 of `model.safetensors`, `tokenizer.json` and `config.json`, `max_tokens`, and the query and passage prefixes. `--model-dir` selects the bundle, and the bundle is identified by the weights hash. An unknown hash fails closed (`unknown model bundle: …`). A tokenizer or config that does not match the row fails closed (`sha256 mismatch for …`).
2. **Model identity in the manifest.** `embed_model` is the registry id, and `embed_weights_sha256` is the weights hash, written by every `candle` index run. No schema change.
3. **Index never mixes models.** Before the first upsert, index mode refuses a DB whose manifest names another model or another weights hash, and a DB that has vectors but no manifest (`index_model_mismatch:…`, `index_model_unknown:…`, exit 1, DB unchanged). No flag overrides it. Query mode keeps the explicit `--allow-stale-index` lab override (read-only, WARN on stderr).
4. **Backward compatibility.** The MiniLM-L6 id stays `candle-minilm-l6-v2`. A manifest with that id and a NULL hash (v0.1.0) is accepted, and the next index run with the same model writes the hash.
5. **Text role in the trait.** `Embedder::embed` is for documents and `Embedder::embed_query` is for queries (by default the same). Prefixes and truncation come from the registry row.
6. **A retrieval suite is the gate for the registry.** No model is recommended, or added to the registry, without numbers from the versioned suite (`tests/fixtures/retrieval/`). The choice rule is fixed in the design before measuring.

## Consequences

- Changing models means a new `--db`. `kp-lynx-query` must re-index when it switches models, and needs a keen-platypus task to pass `--model-dir` at all.
- A MiniLM-L6 bundle with a different `tokenizer.json` or `config.json` than the operator's now fails to load. This is the correct fail-closed behaviour, and `models/README.md` names the expected files.
- The multilingual bundles weigh about 460 MB and take 1.5 to 2 s to load per process, against 0.14 s for MiniLM-L6.
- Adding a model is a code change (a registry row, a parity fixture and suite numbers), never a configuration change.

## References

- `docs/desenho/M5.1.md`; latent-lynx#56; #22 (index manifest), #24 (MiniLM parity)
- ADR-0001, ADR-0006, ADR-0007
