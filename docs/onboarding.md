# Onboarding — Latent Lynx

A guided path for engineers joining this crate: what it does, a hands-on quickstart,
how the retrieval pipeline maps to code, and where to read decisions next.

> **If you only do one thing:** index `fixtures/sample.jsonl` and run a `--query`
> against the local database. Retrieval here is real; text generation is not.

## What Lynx is — and what it is not

**Latent Lynx** is the ecosystem’s **local vectorization layer** ([`README.md`](../README.md)):
it reads source-agnostic JSONL (`excerpt` plus `id` or `path`), turns excerpts into
384-dimensional embeddings, and stores them in an embedded **sqlite-vec** database for
KNN search. It is **Rust-only**, **air-gapped** (no runtime model download), and
**retrieve-only** ([`DOUTRINA.md`](../DOUTRINA.md) §§2–3, [`CHANGELOG.md`](../CHANGELOG.md)).

| Lynx **is** | Lynx **is not** |
|-------------|-----------------|
| Deterministic local **retrieval** (similarity search over indexed excerpts) | A **brain** / agent / LLM — it does **not generate text** ([`README.md`](../README.md)) |
| ML for **search** (embeddings) | ML for **classification** (that is Data Boar’s mission: PII/sensitive **findings**) ([`DOUTRINA.md`](../DOUTRINA.md) §4, [`README.md`](../README.md)) |
| One Unix-style tool in a pipe: JSONL → vectors → sqlite-vec | Inventory parsing core (Quirky Quati is an **optional adapter**, not the ingest contract) ([`src/input.rs`](../src/input.rs), [`src/quati.rs`](../src/quati.rs)) |
| Local-first; no vector server (Milvus/Qdrant-server) | Cloud vector DB or call-home ([`DOUTRINA.md`](../DOUTRINA.md) §§5, 7) |

Philosophy and genesis: [`DOUTRINA.md`](../DOUTRINA.md), [`docs/adr/ADR-0000`](adr/ADR-0000-genesis-and-repo-origin.md),
[`docs/adr/ADR-0001`](adr/ADR-0001-language-and-ml-stack.md).

## Prerequisites (~2 minutes)

| Tool | Check | Why |
|------|-------|-----|
| Rust toolchain | `rustc --version`, `cargo --version` | Build and run the crate ([`Cargo.toml`](../Cargo.toml)) |
| Network | Not required for the quickstart below | Default build uses `CandleEmbedder` (needs `--model-dir`); tests use `--embedder mock` |

Clone the repo and `cd` to the crate root. All commands below assume that directory.

## Quickstart (~10 minutes, offline)

These match the [`README.md`](../README.md) examples. Use a throwaway DB path (never commit `*.db`).

### 1. Build and sanity-check tests

```bash
cargo test
```

### 2. Index the sample fixture (semantic, with weights)

```bash
cargo run --features candle -- --model-dir "$LYNX_MODEL_DIR" --input fixtures/sample.jsonl --db /tmp/lynx.db
```

### 2b. Index the sample fixture (test only, not semantic)

```bash
cargo run -- --embedder mock --input fixtures/sample.jsonl --db /tmp/lynx.db
```

**Observed stderr** (representative run on this repo with `--embedder mock`; your paths may differ):

```text
lynx: WARN embedder=mock is a test tool (deterministic, not semantic search)
lynx: embedder=mock-sha256-384 db=/tmp/lynx.db
lynx: skip (meta)
lynx: skip (excerptStatus != EXCERPT_OK)
lynx: skip (malformed json: key must be a string at line 1 column 2)
lynx: skip (empty or missing excerpt)
lynx: done accepted=2 stored=2
```

**Observed stderr** (semantic run with `--features candle --model-dir "$LYNX_MODEL_DIR"`):

```text
lynx: embedder=candle-minilm-l6-v2 db=/tmp/lynx.db
lynx: skip (meta)
lynx: skip (excerptStatus != EXCERPT_OK)
lynx: skip (malformed json: key must be a string at line 1 column 2)
lynx: skip (empty or missing excerpt)
lynx: done accepted=2 stored=2
```

The fixture deliberately includes bad lines; Lynx **skips** them and continues
([`src/input.rs`](../src/input.rs) `iter_jsonl_limited`, [`fixtures/sample.jsonl`](../fixtures/sample.jsonl)).

### 3. Query (KNN, semantic with weights)

```bash
cargo run --features candle -- --model-dir "$LYNX_MODEL_DIR" --db /tmp/lynx.db --query "hello lynx sample" --top-k 3
```

### 3b. Query (KNN, test only, not semantic)

```bash
cargo run -- --embedder mock --db /tmp/lynx.db --query "hello lynx sample" --top-k 3
```

**Observed stderr** (test run with `--embedder mock`):

```text
lynx: WARN embedder=mock is a test tool (deterministic, not semantic search)
lynx: query mode embedder=mock-sha256-384 db=/tmp/lynx.db top_k=3
```

**Observed stderr** (semantic run with `--features candle --model-dir "$LYNX_MODEL_DIR"`):

```text
lynx: query mode embedder=candle-minilm-l6-v2 db=/tmp/lynx.db top_k=3
```

**Observed stdout** (one JSON object + newline; truncated for readability):

```json
{"contract_version":"1.0.0","kind":"lynx_query_hits","hits":[
  {"id":"a.txt","excerpt":"hello lynx sample CPF 000.000.000-00\n",...,"score":0.0599,"distance":15.699,...},
  {"id":"b.md","excerpt":"second file about embeddings\n",...}
]}
```

`--query` does **not** re-index; `--input` is ignored with a stderr notice
([`src/main.rs`](../src/main.rs) `run_query`). Full envelope rules: [`README.md`](../README.md) § Contrato `--query`
and [`docs/ops/QUERY_AND_INDEX_MANIFEST.md`](ops/QUERY_AND_INDEX_MANIFEST.md).

Optional pipe (same index path, stdin instead of `--input`; semantic with weights):

```bash
cat fixtures/sample.jsonl | cargo run --features candle -- --model-dir "$LYNX_MODEL_DIR" --db /tmp/lynx.db
```

Optional pipe (test only, not semantic):

```bash
cat fixtures/sample.jsonl | cargo run -- --embedder mock --db /tmp/lynx.db
```

## Pipeline: JSONL → embeddings → sqlite-vec → KNN

End-to-end flow the CLI implements ([`src/main.rs`](../src/main.rs)):

```text
  fixtures/sample.jsonl (or stdin)
           │
           ▼
  ┌─────────────────────────────────────┐
  │ Ingest: iter_jsonl_limited          │  src/input.rs
  │  • agnostic {excerpt, id|path}      │  optional Quati → src/quati.rs
  │  • per-record byte cap (CWE-400)    │
  └─────────────────────────────────────┘
           │ AcceptedRecord
           ▼
  ┌─────────────────────────────────────┐
  │ Embed: Embedder::embed (384-d)      │  src/embed.rs
  │  • default: CandleEmbedder (feature `candle`, `--model-dir`) │  make_embedder in embed.rs
  │  • test-only: MockEmbedder (`--embedder mock`) │
  └─────────────────────────────────────┘
           │ Vec<f32>
           ▼
  ┌─────────────────────────────────────┐
  │ Store: upsert + vec0 table          │  src/store.rs
  │  • documents (path, excerpt, …)     │  open(), upsert(), write_manifest()
  │  • vec_documents (sqlite-vec KNN)   │
  └─────────────────────────────────────┘
           │
           ▼ (after index, manifest row exists)
  ┌─────────────────────────────────────┐
  │ Query: embed query text → KNN       │  main.rs run_query
  │  • check_index_fresh (manifest)     │  store.rs query()
  │  • JSON envelope on stdout          │
  └─────────────────────────────────────┘
```

**Index path:** `run_index` → `process_one` hashes the excerpt (SHA-256 hex), upserts metadata and vector, collects fingerprint lines, then `write_manifest` when `stored > 0` ([`src/main.rs`](../src/main.rs), [`src/store.rs`](../src/store.rs)).

**Query path:** `make_embedder` → `check_index_fresh` → `embed(query)` → `store::query` (L2 distance via sqlite-vec `MATCH` + `k`) → `build_query_response` ([`src/store.rs`](../src/store.rs) `query`, [`src/main.rs`](../src/main.rs) `distance_to_score`).

## What is RAG? (this repo as the live retrieval half)

**Retrieval-Augmented Generation (RAG)** in the abstract is two steps:

1. **Retrieval** — find the most relevant chunks of grounded text for a question.
2. **Generation** — an LLM (or other generator) reads those chunks and produces an answer.

**Latent Lynx implements step 1 only.** It indexes excerpts once and returns the nearest
neighbors for a query string. There is **no** generation step in this binary: no prompts,
no tokens out, no LLM API ([`DOUTRINA.md`](../DOUTRINA.md) §3, [`CHANGELOG.md`](../CHANGELOG.md)).

Concrete mapping to this pipeline:

| RAG stage | In Lynx v0.1.0 |
|-----------|----------------|
| Chunking / corpus | One JSONL record → one stored excerpt (`chunk_strategy`: `whole-excerpt-v1`) ([`src/store.rs`](../src/store.rs)) |
| Embedding | `Embedder::embed` ([`src/embed.rs`](../src/embed.rs)) |
| Vector index | `vec_documents` via sqlite-vec ([`src/store.rs`](../src/store.rs)) |
| Retrieval | `--query` → `lynx_query_hits` envelope ([`src/main.rs`](../src/main.rs)) |
| Generation | **Not in scope** — downstream tools (e.g. Keen Platypus) may consume hits |

Why local RAG-style retrieval matters for the roster is spelled out in [`README.md`](../README.md)
(sovereignty, cost, privacy): index once, query locally, pass only relevant **slices** onward if you choose.

## Honest status (v0.1.0)

Do not treat mock retrieval as semantic quality proof.

| Topic | Reality in this repo |
|-------|----------------------|
| Default embedder | **`CandleEmbedder`** (`candle-minilm-l6-v2`): real MiniLM semantics, feature `candle`, `--model-dir` with local safetensors; **no silent download** ([`src/embed.rs`](../src/embed.rs), [`CHANGELOG.md`](../CHANGELOG.md)) |
| Test-only embedder | **`MockEmbedder`** (`mock-sha256-384`): SHA-256–derived 384 floats, **not** MiniLM semantics; explicit `--embedder mock` only ([`src/embed.rs`](../src/embed.rs), [`CHANGELOG.md`](../CHANGELOG.md)) |
| Semantic retrieval | **`CandleEmbedder`**: `all-MiniLM-L6-v2`, feature `candle`, `--model-dir` with local safetensors; **no silent download** ([`Cargo.toml`](../Cargo.toml), [`src/embed.rs`](../src/embed.rs)) |
| Version scope | **0.1.0** — local air-gapped retrieval, stale-index fail-closed; known limits in [`CHANGELOG.md`](../CHANGELOG.md) (parity canary, smoke benchmark, no retrieval quality suite) |
| Consumers | Known integration: Keen Platypus Stage 5 (`kp-lynx-query`) per [`README.md`](../README.md) — envelope coordination noted in [`docs/ops/QUERY_AND_INDEX_MANIFEST.md`](ops/QUERY_AND_INDEX_MANIFEST.md) |

Weights layout: [`models/README.md`](../models/README.md). Threat model for copied DBs: [`README.md`](../README.md) § Ameaça do store.

## Query envelope and index manifest (read elsewhere)

Do not duplicate the full contract here:

- **`--query` stdout** — version `1.0.0`, `kind: lynx_query_hits`, hit fields, exit codes: [`README.md`](../README.md) and [`docs/ops/QUERY_AND_INDEX_MANIFEST.md`](ops/QUERY_AND_INDEX_MANIFEST.md).
- **Index manifest** — `embed_model`, optional `embed_weights_sha256`, `source_fingerprint`, stale detection (`missing_index_manifest`, `stale_index:*`): [`docs/ops/QUERY_AND_INDEX_MANIFEST.md`](ops/QUERY_AND_INDEX_MANIFEST.md), implemented in [`src/store.rs`](../src/store.rs) `check_index_fresh` / `write_manifest`.

## Local quality gate and architecture docs

Before you push or open a PR, run the local gate ([`.cursor/rules/check-all-gate.mdc`](../.cursor/rules/check-all-gate.mdc)):

```sh
scripts/check-all.sh                  # full gate
scripts/check-all.sh --skip-security  # Rust tier only (not pre-push proof)
scripts/check-all.sh --security-only  # security tier only
```

Exit **0** = verified green · **1** = real failure · **2** = missing tool (not approval). CI mirrors Rust/deps scanning per [`README.md`](../README.md) § Gate local.

**Architecture decisions (read after the quickstart):**

| Doc | Topic |
|-----|--------|
| [`docs/adr/ADR-0000`](adr/ADR-0000-genesis-and-repo-origin.md) | Why this repo exists |
| [`docs/adr/ADR-0001`](adr/ADR-0001-language-and-ml-stack.md) | Rust, candle, sqlite-vec |
| [`docs/adr/ADR-0002`](adr/ADR-0002-umadr-canonical-reference-stub.md) | UMADR pointers |
| [`DOUTRINA.md`](../DOUTRINA.md) | Non-negotiable principles |
| [`AGENTS.md`](../AGENTS.md) | Agent/operator workflow in this satellite |

Portuguese mirror of this guide: [`docs/onboarding.pt_BR.md`](onboarding.pt_BR.md).
