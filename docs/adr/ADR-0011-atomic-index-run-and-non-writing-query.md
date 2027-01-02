# ADR-0011: Atomic index run, and a query that never writes

- **Status:** Accepted
- **Date (UTC):** 2026-12-30
- **Authors:** Jcode (agent), at the operator's request
- **Deciders:** the operator (chat, 2027-01-01)

## Status history

- **2026-12-30:** Proposed, with the implementation in the same PR so the operator can judge both.
- **2027-01-01:** Accepted by the operator.

## Context

Each case below was reproduced by a failing test in `tests/index_atomicity.rs` before the change:

- Every record was committed on its own, and the manifest came last. A run killed halfway through a first index left vectors without a manifest, and the DB was then refused forever (`index_model_unknown`). On a reindex, the old manifest stayed in place over a mix of old and new records.
- A `--query` during a reindex saw the half-written index.
- A read error in the middle of the input was treated as the end of the input. A truncated index was reported as complete, with exit 0.
- `source_fingerprint` covered only the records of the last run, not the index it describes.
- `--query` on a missing `--db` created an empty DB. A consumer that checks "does the file exist?" to decide on a reindex is misled by it.

## Decision

1. **One transaction per index run.** `run_index` opens an `IMMEDIATE` transaction before the model guard and commits it after the manifest. Any fatal error, or a kill, leaves the previous index as it was.
2. **A bad record is still skipped, not fatal.** Each upsert runs in a savepoint, so a record is stored whole or not at all (DOUTRINA, item 6).
3. **A read error on the input is fatal:** `lynx: fatal: read input: …`, exit 1, nothing stored.
4. **The cache does not spill during the run** (`PRAGMA cache_spill = OFF`). Readers keep seeing the previous index until the commit. The cost is RAM proportional to the pages written by the run.
5. **The fingerprint covers every row of `documents`.** The line format does not change. A one-shot index and an incremental one with the same content have the same fingerprint.
6. **`--query` opens the DB without `CREATE` and without touching the schema.** The messages do not change: `missing_index_manifest` for a missing file, `open db: …` for a missing directory. The connection is not read-only, because only a writable one can roll back the journal that a killed run leaves.
7. **A manifest with a newer `schema_version` is refused in both modes:** `index_schema_unsupported: index=<n> supported=<n> (use a newer latent-lynx)`. This has to ship before the first schema bump (M6) to be of any use.

## Consequences

- An interrupted run loses its own progress. Before, the progress of a first run was already unusable.
- Two index runs on the same `--db` no longer interleave. The second one waits up to 5 seconds and then fails with `begin index: database is locked`. A producer that is slow to feed the pipe holds the write lock meanwhile. Queries are not affected.
- The stored fingerprint of an index built incrementally changes on its next run. Nothing compares it today.
- The query contract 1.0.0, the exit codes and the DB schema do not change.
- Removing documents and skipping unchanged ones stay out: they belong to latent-lynx#77, which asks for its own design.

## Alternatives not taken

- **WAL journal mode:** it also unblocks readers, but it changes the file persistently and adds `-wal` and `-shm` files next to an index that operators copy as a single file.
- **Commit in batches:** it bounds the RAM, but brings back the half-written index.

## References

- latent-lynx#77, #72, #22; ADR-0008 (index model guard); `docs/ops/QUERY_AND_INDEX_MANIFEST.md`
- <https://www.sqlite.org/lang_transaction.html>, <https://www.sqlite.org/pragma.html#pragma_cache_spill>
