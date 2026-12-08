# ADR-0006 — The published binary is built with `--features candle`

- **Status:** Accepted
- **Date (UTC):** 2026-12-07
- **Authors:** arquiteto-senior (agent), from the operator's answer
- **Deciders:** Fabio Leitao (operator)

## Status history

- **2026-12-07:** Accepted — the operator answered question P4 of the plan in the chat: "NADA de MOCK" (no mock); the Release publishes the real binary built with `--features candle`. Recorded in latent-lynx#48 (task F0.4). Decision DM1.2-e of the M1.2 design (PR #47).
- **2026-12-07:** P5 answered by the operator: yes, the CLI default changes to `candle`, and the mock stays only for the tests ("esse pode ser mock"). Implemented by task M1.4 (latent-lynx#50). The design decisions are in ADR-0007.

## Context

ADR-0001 put the real MiniLM embedder behind the Cargo feature `candle` and kept a deterministic `MockEmbedder` as the default, so the scaffold and the CI could run without the model weights. ADR-0003 (item 3) described the runtime SBOM for the default build, without `candle`. Before the first Release, the plan asked the operator whether the published binary would be the mock-only default build (P4).

## Decision

1. **Every binary published in a GitHub Release is built with `--features candle`.** It does real semantic search with `--embedder candle --model-dir <dir>`.
2. **No package carries the model weights.** The operator places them in the directory, and their sha256 is checked (`models/README.md`). Neither the release workflow nor the binary downloads them.
3. **The mock is a test tool, not a product.** The default build without `candle` stays, so the CI and the tests that do not need the weights run without them (R5). No published artifact, README line, or release note presents the mock as what the product does.
4. **The runtime SBOM records the `candle` feature set** of the published artifact (amendment to ADR-0003, item 3).

## Open question (answered 2026-12-07, see Status history and ADR-0007)

- **P5 (open):** does the CLI default for `--embedder` change from `mock` to `candle` in 0.1.0? Working assumption: yes, by the same answer. Without `--embedder`, the CLI uses `candle` and fails closed with a clear message when `--model-dir` is missing, and the mock is only reachable through an explicit option (task M1.4, latent-lynx#50). If the answer is no, M1.4 is dropped, and the README keeps describing the `mock` default as a CLI fact, never as the published binary.

## Consequences

- The release workflow compiles and tests with `--features candle`, which makes task F0.3 (latent-lynx#46, the `candle` tests compile in the gate) a prerequisite of M1.2.
- The CI does not have the weights, so the `candle` tests there only prove the feature compiles. Semantic parity with the weights is checked in the acceptance of M1.2 and in the local gate of M1.3.
- The `candle` crates and `tokenizers` (with `onig`, C code) are in the shipped binary, so they are in the supply-chain scope of ADR-0003.

## References

- `docs/plano.md` (PR #30), P4 and P5; latent-lynx#26, #34, #46, #50
- ADR-0001, ADR-0003, ADR-0005
