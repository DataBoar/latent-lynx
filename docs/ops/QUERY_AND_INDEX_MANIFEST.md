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

Written at the end of a successful index run (`stored > 0`):

| Field | Meaning |
|-------|---------|
| `embed_model` | `Embedder::name()` used to build vectors |
| `embed_weights_sha256` | optional pin when candle weights are loaded (#24) |
| `chunk_strategy` | `whole-excerpt-v1` (one chunk per JSONL record today) |
| `source_fingerprint` | SHA-256 of sorted `path\\tsource_hash\\texcerpt_hash` lines |

## Stale index detection

On `--query`, Lynx loads the manifest and **refuses** (exit failure) when:

- manifest missing → `missing_index_manifest`
- `embed_model` differs → `stale_index:embedder_mismatch`
- manifest has `embed_weights_sha256` and runtime differs → `stale_index:weights_sha256_mismatch`

Lab override: `--allow-stale-index` prints `lynx: WARN stale_index:…` and continues.

Re-index after upgrading Lynx or switching embedder/mock vs candle.

**Nota:** um índice gravado pelo padrão antigo (`MockEmbedder`, `embed_model = mock-sha256-384`) é recusado pelo padrão novo (`CandleEmbedder`) com `stale_index:embedder_mismatch`. Reindexe com o `candle` ou consulte com `--embedder mock`.

## Consumer coordination

**Keen Platypus `kp-lynx-query`** (and any subprocess parser) must be updated to read the wrapped envelope instead of a bare `[{path,distance}]` array. That is a **separate coordination follow-up**, not part of the Lynx #22 slice.
