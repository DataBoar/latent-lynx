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

## Index manifest (`index_manifest` table)

Written at the end of a successful index run (`stored > 0`), in the same transaction as the documents and vectors (ADR-0011, proposed):

| Field | Meaning |
|-------|---------|
| `embed_model` | `Embedder::name()` used to build vectors (e.g. `candle-minilm-l6-v2`, `candle-paraphrase-multilingual-minilm-l12-v2`, `candle-multilingual-e5-small`) |
| `embed_weights_sha256` | SHA-256 of `model.safetensors`; **never NULL for candle embedders** (v0.1.0 wrote NULL for L6; compat path accepts NULL + same name and upgrades to non-NULL on next index) |
| `chunk_strategy` | `whole-excerpt-v1` (one chunk per JSONL record today) |
| `source_fingerprint` | SHA-256 of sorted `path\tsource_hash\texcerpt_hash` lines, one per row of `documents` (the whole index, not only the last run) |

### Manifest schema

Schema version **1** (`MANIFEST_SCHEMA_VERSION = 1`). Columns already exist; no migration needed.

```sql
CREATE TABLE index_manifest (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    schema_version INTEGER NOT NULL,
    embed_model TEXT NOT NULL,
    embed_weights_sha256 TEXT,          -- non-NULL for candle; v0.1.0 wrote NULL
    chunk_strategy TEXT NOT NULL,
    source_fingerprint TEXT NOT NULL,
    built_at_utc TEXT NOT NULL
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