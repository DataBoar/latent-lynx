# Query output and index manifest (latent-lynx#22)

## `--query` stdout envelope

Version **1.0.0** (`kind: lynx_query_hits`):

```json
{
  "contract_version": "1.0.0",
  "kind": "lynx_query_hits",
  "hits": [
    {
      "id": "a.txt",
      "excerpt": "...",
      "locator": { "path": "a.txt", "chunk_index": 0 },
      "score": 0.91,
      "distance": 0.09,
      "chunk_index": 0
    }
  ]
}
```

- **`score`:** `1 / (1 + distance)` (L2 from sqlite-vec; higher is closer).
- **`parent_id`:** omitted when null (parent/child chunks are follow-ups #22-C/E).

## Scoped contract 2.0.0 (`kind: lynx_context_hits`)

Opt-in, for consumers that need scope, provenance and a hard size limit (ADR-0013):

```sh
latent-lynx --db docs.db --namespace my-project --input docs.jsonl --model-dir models/…
latent-lynx --db docs.db --namespace my-project --query "…" --contract 2.0.0 \
  --corpus docs --top-k 20 --budget 8000 --budget-unit utf8-bytes --model-dir models/…
```

Fields, selection rules and errors: [`docs/desenho/M6.1.md`](../desenho/M6.1.md) (pt-BR). Examples: `tests/fixtures/contrato_contexto/validos/`. `--budget-unit tokens` has no registered profile yet and is refused.

## Index manifest (`index_manifest` table)

Written at the end of a successful index run (`stored > 0`), in the same transaction as the documents and vectors (ADR-0011):

| Field | Meaning |
|-------|---------|
| `embed_model` | `Embedder::name()` used to build vectors (e.g. `candle-minilm-l6-v2`, `candle-paraphrase-multilingual-minilm-l12-v2`, `candle-multilingual-e5-small`) |
| `embed_weights_sha256` | SHA-256 of `model.safetensors`; **never NULL for candle embedders** (v0.1.0 wrote NULL for L6; compat path accepts NULL + same name and upgrades to non-NULL on next index) |
| `chunk_strategy` | `whole-excerpt-v1` (one chunk per JSONL record today) |
| `source_fingerprint` | SHA-256 of sorted `path\tsource_hash\texcerpt_hash` lines, one per row of `documents` (the whole index, not only the last run). With a namespace, each line is a JSON array that also has `corpus` and `source` |
| `namespace` | Value of `--namespace`, or NULL. Repeated in each row of `documents` |

### Manifest schema

Schema version **2** (`MANIFEST_SCHEMA_VERSION = 2`). An index run adds the missing columns to a version 1 index; a query never does.

```sql
CREATE TABLE index_manifest (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    schema_version INTEGER NOT NULL,
    embed_model TEXT NOT NULL,
    embed_weights_sha256 TEXT,          -- non-NULL for candle; v0.1.0 wrote NULL
    chunk_strategy TEXT NOT NULL,
    source_fingerprint TEXT NOT NULL,
    built_at_utc TEXT NOT NULL,
    namespace TEXT                      -- schema 2
);
```

## Index guard — write path (`run_index`)

Before the first `upsert`, Lynx calls `store::check_index_writable(conn, embed_model, weights_sha256)`. The guard implements the decision table below; **no flag disables it**.

| DB state | Result | Message (exact) |
|---|---|---|
| no manifest, no documents | Ok | — |
| manifest with same `embed_model` AND same `weights_sha256` | Ok (incremental reindex) | — |
| manifest with same `embed_model` AND stored hash is NULL (v0.1.0 compat) | Ok (upgrades to non-NULL on write) | — |
| manifest with **different** `embed_model` | Err | `index_model_mismatch:embedder: index=<id> run=<id> (use a new --db to change model)` |
| same `embed_model`, stored hash **differs** from runtime | Err | `index_model_mismatch:weights_sha256: index=<hex> run=<hex ou (none)> (use a new --db to change model)` |
| no manifest, but documents exist (left by a version without atomic runs) | Err | `index_model_unknown: db has <n> vectors and no index manifest (use a new --db)` |

The namespace is checked next: a run whose `--namespace` differs from the stored one, or is missing on one side, gets `index_namespace_mismatch: index=<a> run=<b> (use one --db per namespace)`. An index with a namespace also has a trigger that aborts inserts without one, which stops v0.1.0 from writing to it.

On `Err`: CLI prints `lynx: fatal: <message>`, exit 1, stdout empty, **DB unchanged** (no docs, vectors, or manifest modified).

## Stale index detection — read path (`--query`)

On `--query`, Lynx loads the manifest and **refuses** (exit failure) when:

- manifest or `--db` file missing → `missing_index_manifest` (the file is not created)
- manifest `schema_version` newer than this binary → `index_schema_unsupported: index=<n> supported=<n> (use a newer latent-lynx)` (index mode refuses it too)
- `embed_model` differs → `stale_index:embedder_mismatch: index=<id> query=<id>`
- manifest has non-NULL `embed_weights_sha256` and runtime differs → `stale_index:weights_sha256_mismatch: index=<hex> query=<hex>`
- manifest has NULL hash and same `embed_model` → **accept** (v0.1.0 compat; L6 name could only come from L6 bundle)

Lab override: `--allow-stale-index` prints `lynx: WARN stale_index:…` and continues (exit 0 if KNN runs).

Re-index after upgrading Lynx or switching embedder (candle ↔ mock, or different candle model).

## Consumer coordination

**Keen Platypus `kp-lynx-query`** (and any subprocess parser) must read the wrapped envelope instead of a bare `[{path,distance}]` array. That is a **separate coordination follow-up**, not part of the Lynx #22 slice.

## Error message contract

The messages above are **exact** (string match in tests `tests/index_model_guard.rs`, D5.1-13..16). Do not reword without updating tests and ADR.