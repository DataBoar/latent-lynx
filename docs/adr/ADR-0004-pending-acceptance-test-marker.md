# ADR-0004 — Pending acceptance tests in Rust: `should_panic` plus a `pendente` helper

- **Status:** Proposed
- **Date (UTC):** 2026-12-07
- **Authors:** arquiteto-senior (agent)
- **Deciders:** pending operator ratification

## Status history

- **2026-12-07:** Proposed — latent-lynx#48 (task F0.4). Requested by the arquiteto-senior in PR #47. The team writes black-box acceptance tests before the implementation, and they need a "pending" mark as strict as pytest `xfail(strict=True)`.

## Context

The QA writes acceptance tests from the task design before the developer implements the task. Those tests must be merged while they still fail, and the mark that allows this has to meet three rules:

1. A pending test whose check **passes** must break the run, so a forgotten mark cannot hide a finished feature.
2. A **setup** failure (missing fixture, binary that does not start, temp dir error) must not count as the expected failure.
3. It must work with plain `cargo test`, the same command the CI and `scripts/check-all.sh` run.

Rust has no `xfail`. `#[ignore]` fails rule 1: an ignored test that would pass is never run by default and never fails.

## Decision

1. A pending acceptance test carries `#[should_panic(expected = "PENDENTE[<ID>]")]`, where `<ID>` is the acceptance ID from the design (`A<task>-<n>`).
2. The "then" part of the test (assertions only, over values already collected) runs inside `pendente("<ID>", || { ... })` from `tests/comum/mod.rs`. On failure, the helper re-panics with `PENDENTE[<ID>]: <original message>`. On success it returns and prints `PENDENTE[<ID>] PASSOU` to stderr, so `should_panic` reports `test did not panic as expected`.
3. The "given" and "when" parts (fixtures, temp dirs, running the binary, reading files) stay **outside** the closure. A panic there carries another message, so `should_panic(expected = ...)` fails the test.
4. A pending test that needs the MiniLM weights reads them through `pesos_ou_pendente("<ID>")`. Without `LYNX_MODEL_DIR` it panics with the pending marker: the test counts as pending and unverified, visibly, instead of returning early as passed.
5. `#[ignore]` is forbidden on acceptance tests. The mark needs the test targets to unwind. Cargo ignores the profile `panic` setting for test targets (checked with `panic = "abort"` in `dev` and `release`, no change in the results), so the only thing to avoid is the unstable `-Z panic-abort-tests`.
6. The developer removes the mark in the PR that implements the task. That PR must leave no `PENDENTE[A<task>-` in `tests/`.

The exact helper code and the helper's own tests (DB-1 to DB-4) are in `docs/arquitetura.md`, section "Testes de aceitação e a marca de pendente". The QA creates `tests/comum/mod.rs` in the first acceptance PR that has a pending test.

## Evidence

Tested on 2026-12-07 in a throwaway crate with rustc 1.100.1, under `cargo test --no-fail-fast` and `cargo test --no-fail-fast --release`, with and without `LYNX_MODEL_DIR`, and again with `panic = "abort"` in the `dev` and `release` profiles. Every combination gave the results below, and the helper's own tests (DB-1 to DB-4) passed:

| Case | Result |
| --- | --- |
| Check fails (not implemented) | `ok` |
| Check passes with the mark still on | FAILED, `test did not panic as expected` |
| Setup fails outside the closure | FAILED, `panic did not contain expected string` |
| Attribute ID `A9-1`, call ID `A9-10` | FAILED (the `]` keeps one ID from being a prefix of another) |
| Weights test, no `LYNX_MODEL_DIR` | `ok` (pending, reported on stderr) |
| Weights test, `LYNX_MODEL_DIR` set, behavior done | FAILED, `test did not panic as expected` |

`cargo clippy --all-targets -- -D warnings` and `rustfmt --check` were clean on the helper.

## Consequences

- Pending tests are reported as passed (`ok`) by `cargo test`. To list them: `grep -rn 'should_panic(expected = "PENDENTE\[' tests/`.
- Nothing mechanical stops a contributor from putting setup inside the closure. The reviewer checks it on every acceptance PR.
- The strict check on weights tests only bites where the weights exist (local gate in M1.3, the operator's machine). In the CI they stay pending and unverified.
- No new dependency: `std::panic::catch_unwind` and the `cargo test` harness only.

## Alternatives considered

- `#[ignore = "pending"]`: not strict (rule 1).
- A proc-macro attribute (`#[pendente("A1.4-1")]`): cleaner call site, but a new crate to maintain for one helper.
- A wrapper script that runs `cargo test -- --ignored` and inverts the result: cannot tell a setup failure from the expected one (rule 2), and adds a second test command.
