# ADR-0007 — The CLI defaults to the `candle` embedder; the mock runs only when asked for

- **Status:** Proposed
- **Date (UTC):** 2026-12-07
- **Authors:** arquiteto-senior (agent)
- **Deciders:** Fabio Leitao (operator) for item 1 (answer to P5); items 2 to 5 await the operator's ratification

## Status history

- **2026-12-07:** Proposed in the M1.4 design (`docs/desenho/M1.4.md`, latent-lynx#50). Item 1 is the operator's answer to P5 in the chat: yes, the mock stays only for the tests ("esse pode ser mock"). It closes the open question in ADR-0006.

## Context

Until now, `--embedder` defaulted to `mock` (`src/main.rs`), so the CLI ran a deterministic, non-semantic embedder whenever the caller did not choose one. ADR-0006 made the published binary a `--features candle` build ("NADA de MOCK"). It left P5 open: should the CLI default change too? The operator answered yes. Two callers in keen-platypus already depend on the CLI's behaviour:
- `kp-lynx-query` always passes `--embedder` and defaults to `mock` on its side;
- `kp-striker` passes only `--db`.

## Decision

1. **The default of `--embedder` is `candle`.** Without `--embedder`, the CLI builds the MiniLM embedder. It fails closed when the binary was built without `--features candle` or when `--model-dir` is missing.
2. **Validation stays in `make_embedder`, not in `clap`.** The flag stays a `String`. Every refusal goes to stderr as `lynx: fatal: <reason>` and exits with 1, the "fatal" code of the README table. The existing messages (`requires building with \`--features candle\``, `requires --model-dir`, `unknown embedder '<value>'`) do not change, because the release smoke check and the acceptance tests match them. A `clap` value enum or `required_if_eq` would exit with 2 and print without the `lynx:` prefix.
3. **`--embedder ""` is no longer an alias of `mock`.** It is refused as an unknown embedder.
4. **Every run with the mock prints `lynx: WARN embedder=mock is a test tool (deterministic, not semantic search)` to stderr**, once per run, never to stdout.
5. **The mock stays compiled in every build, including the published one, and runs only with `--embedder mock`.** A separate Cargo feature that removes it from the release would double the build matrix. The operator did not ask for it.

## Consequences

- The default build without `candle` (CI, `cargo test`) refuses to run without `--embedder mock`. Tests and examples that need no weights pass `--embedder mock` explicitly (R5 still holds).
- An index written by the old default (`mock-sha256-384`) is refused by a `candle` query with `stale_index:embedder_mismatch`. It must be re-indexed or queried with `--embedder mock`.
- `kp-striker` stops indexing its reports (it gets exit 1 and logs `[lynx] latent-lynx falhou`). `kp-lynx-query` keeps working on the mock, and cannot use `candle` until it passes `--model-dir`. Both changes belong to keen-platypus.
- The `candle` branch of the CLI tests runs only under `cargo test --features candle` (the release build, D1.2-1, and the M1.3 local gate). The per-PR gate checks and lints that branch but does not run it.

## References

- `docs/desenho/M1.4.md`; `docs/plano.md` (PR #30), P5 and task M1.4
- ADR-0001, ADR-0006; latent-lynx#50, #33, #35, #46
