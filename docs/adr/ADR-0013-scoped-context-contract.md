# ADR-0013: Scoped context contract 2.0.0, one namespace per index, rank-greedy budget

- **Status:** Accepted
- **Date (UTC):** 2027-01-01
- **Authors:** Jcode (agent), at the operator's request
- **Deciders:** the operator (chat, 2027-01-01)

## Status history

- **2027-01-01:** Proposed in the M6.1 design (`docs/desenho/M6.1.md`, latent-lynx#73). No runtime code yet.
- **2027-01-01:** Accepted by the operator.
- **2027-01-01:** Consequence on v0.1.0 writers corrected after the security review asked by latent-lynx#73. The decision does not change.

## Context

latent-lynx#72 wants retrieval under a token budget, scoped and with provenance, without breaking `lynx_query_hits` 1.0.0, which keen-platypus reads. Facts that shaped the decision:

- `documents.path` is unique per database, so two projects in one file overwrite each other's records.
- The budget belongs to the consumer's model. The embedder's tokenizer counts something else.
- A throwaway probe on the pinned `sqlite-vec` 0.1.9 (20,000 vectors, 10% in scope, exact ties on purpose) showed that `document_id IN (subquery)` filters before the KNN cut and returns the same distances as an exact search over the subset. It also showed that the KNN cuts ties in an internal order, so the ids at the cut depend on the access path.

## Decision

1. **New contract, opt-in.** `--contract 2.0.0` emits `kind: lynx_context_hits`. Without the flag, the output stays `lynx_query_hits` 1.0.0, byte for byte.
2. **One index, one namespace.** The namespace is an argument of the operator, stored in the manifest. It never comes from a record. Contract 2.0.0 requires `--namespace` and refuses an index with another one or with none.
3. **Filters inside the index** are exact match on `corpus` and `source`, and a byte prefix on `path`. They apply before the cut. A record without the field does not match.
4. **Total order:** distance, then `path` in byte order, then `chunk_index`. Contract 2.0.0 uses an exact scan over the filtered rows instead of the `vec0` KNN.
5. **The budget is a hard limit** in `utf8-bytes` or in `tokens`. `tokens` requires a profile from a closed registry. An unavailable count is fatal and never becomes an estimate.
6. **Selection is `rank-greedy-v1`:** walk the ranking, take each chunk that still fits, skip the ones that do not. Chunks are indivisible and never truncated.
7. **No stale override** in contract 2.0.0.

## Consequences

- Isolation between projects is a file boundary, not a `WHERE` clause that someone can forget. Searching two projects takes two calls, and their scores are comparable only under the same model.
- The schema goes to 2 with added columns only. An index without a namespace has to be rebuilt in a new `--db` to serve contract 2.0.0, and keeps serving 1.0.0.
- v0.1.0 does not read the schema version and commits each record before the manifest. Killed halfway, it could leave records of another project under the namespace. The namespace is therefore repeated in each row, a trigger aborts inserts without it, and contract 2.0.0 filters by it.
- The exact scan cost about 24 ms against 9 ms for the filtered KNN in the probe, on a machine with other loads. It is a reference, not a published limit. The implementation measured 131 ms against 18 ms at 20,000 records without a filter (`docs/desenho/M6.1.md`).
- The sum of per-excerpt counts is not the size of the final prompt. The consumer adds its own wrapper and keeps a margin.
- Greedy by rank can leave budget unused. It is explainable and keeps the best hits first.

## Alternatives not taken

- **Namespace column or `vec0` partition key:** faster in the probe (0.9 ms), but it needs a rebuild of both tables and makes every query one forgotten filter away from a leak.
- **Extra fields in 1.0.0:** a strict consumer would break, and a lenient one would ignore the budget.
- **Knapsack by score per token:** better fill, but it can drop the best hit and is harder to explain.
- **Truncating a chunk to fit:** changes the evidence that the locator and the hash point to.
- **MiniLM tokenizer as the budget counter:** wrong model.

## References

- latent-lynx#72, #73, #74, #75, #20; ADR-0008, ADR-0011, ADR-0012; `docs/PLAN_CONTEXT_RETRIEVAL_BUDGET.md`
