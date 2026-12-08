# Brown-bag outline — Latent Lynx (~30 minutes)

**Audience:** Engineers touching retrieval, local RAG glue, or Keen Platypus integration.  
**Goal:** Show what Lynx actually does (retrieve-only, local sqlite-vec), run it live, and set honest limits.  
**Facilitator prep:** Read [`docs/onboarding.md`](../onboarding.md) once; have Rust built; DB at `/tmp/lynx-brownbag.db`.

---

## 0. Title & framing (2 min)

- **Title:** “Local retrieval without a brain — Latent Lynx in the roster”
- **One-liner:** JSONL excerpts → embeddings → sqlite-vec → KNN JSON hits; **no text generation** ([`DOUTRINA.md`](../../DOUTRINA.md) §3).
- **Not today:** PII classification (Boar), agent loops (Zero), cloud vector DBs ([`DOUTRINA.md`](../../DOUTRINA.md) §§4, 7).

**Discussion prompt:** Where in your workflow do you already export “the whole repo” to an external model?

---

## 1. Problem & roster fit (5 min)

Talking points (from [`README.md`](../../README.md), [`docs/adr/ADR-0000`](../adr/ADR-0000-genesis-and-repo-origin.md)):

- Index once, query locally — sovereignty, cost, privacy.
- Unix pipe: Quati (optional adapter) → Lynx → downstream consumer (e.g. `kp-lynx-query`).
- **Classify ≠ retrieve:** Boar findings vs Lynx vectors — zero mission overlap.

**Discussion prompt:** What would break if we bolted embeddings into the inventory script?

---

## 2. Architecture walk-through (5 min)

Whiteboard the pipeline ([`docs/onboarding.md`](../onboarding.md) diagram):

| Step | Code home |
|------|-----------|
| JSONL ingest + skips | [`src/input.rs`](../../src/input.rs), [`src/quati.rs`](../../src/quati.rs) |
| `Embedder` trait | [`src/embed.rs`](../../src/embed.rs) — `MockEmbedder` vs `CandleEmbedder` |
| sqlite-vec + manifest | [`src/store.rs`](../../src/store.rs) |
| CLI modes | [`src/main.rs`](../../src/main.rs) — `run_index` / `run_query` |

**Honest flag:** Default build = **mock** (deterministic hash vectors, not semantic MiniLM) ([`CHANGELOG.md`](../../CHANGELOG.md)).

**Discussion prompt:** When is mock enough (CI, contract tests) vs when do you need `--features candle`?

---

## 3. Live demo — same commands as onboarding (10 min)

Run from crate root; narrate stderr vs stdout.

```bash
# Clean DB
rm -f /tmp/lynx-brownbag.db

# Index fixture (show skips on bad lines) — test mode with mock embedder
cargo run -- --embedder mock --input fixtures/sample.jsonl --db /tmp/lynx-brownbag.db

# Query — stdout is ONLY the JSON envelope — test mode with mock embedder
cargo run -- --embedder mock --db /tmp/lynx-brownbag.db --query "hello lynx sample" --top-k 3
```

Expected talking beats:

- `accepted=2 stored=2` — only `EXCERPT_OK` file lines from [`fixtures/sample.jsonl`](../../fixtures/sample.jsonl).
- Top hit should be `a.txt` for this query string with mock embedder (same as integration test in [`src/store.rs`](../../src/store.rs)).
- `contract_version` / `kind` — contract for consumers ([`docs/ops/QUERY_AND_INDEX_MANIFEST.md`](../ops/QUERY_AND_INDEX_MANIFEST.md)).

Optional stretch (only if weights already on disk): mention `cargo run --features candle -- --embedder candle --model-dir …` — **do not** demo download; air-gap rule ([`src/embed.rs`](../../src/embed.rs)).

**Discussion prompt:** Who parses stdout today, and what breaks if they expect a bare array?

---

## 4. RAG primer anchored on Lynx (5 min)

- Define RAG: retrieval + generation.
- Lynx = **retrieval half only**; generation is explicitly out of scope ([`CHANGELOG.md`](../../CHANGELOG.md) “Retrieve-only”).
- Show how a hypothetical downstream LLM would only see `hits[].excerpt` — operator choice, not Lynx behavior.

**Discussion prompt:** What redaction must happen *before* indexing vs at query time? (Store threat: [`README.md`](../../README.md) § Ameaça do store.)

---

## 5. Contracts, stale index, and limits (3 min)

- Manifest mismatch → `stale_index:*` or `missing_index_manifest` ([`src/store.rs`](../../src/store.rs) `check_index_fresh`).
- `--allow-stale-index` = lab only (stderr WARN).
- v0.1.0 limits: no retrieval quality suite; MiniLM parity is a single canary ([`CHANGELOG.md`](../../CHANGELOG.md)).

**Discussion prompt:** When should CI index with mock but production index with candle?

---

## 6. Contributing & gate (2 min)

- Local gate: `scripts/check-all.sh` ([`README.md`](../../README.md) § Gate local).
- ADRs for stack genesis: [`docs/adr/ADR-0001`](../adr/ADR-0001-language-and-ml-stack.md).
- Agents: full GitHub thread before `Closes` — [`AGENTS.md`](../../AGENTS.md).

**Close:** Point attendees to [`docs/onboarding.md`](../onboarding.md) for self-serve repetition.

---

## What we are **not** covering (say explicitly)

- Full slide deck, quiz, or facilitator script (outline only per issue #28).
- Candle weight provisioning (`models/README.md`) unless the room already has bundles.
- SBOM/provenance workflow ([`docs/adr/ADR-0003`](../adr/ADR-0003-dual-cyclonedx-sbom-provenance.md)) — separate session.

Portuguese mirror: [`docs/training/BROWN_BAG_OUTLINE.pt_BR.md`](BROWN_BAG_OUTLINE.pt_BR.md).
