# M1 — v0.1.0 release path (DataBoar/latent-lynx #50, #34, #33). Branch `tarefa/F0.3-candle-gate` (PR #54).

Goal: everything needed to tag `v0.1.0` and publish a GitHub Release with the real `candle` binary.
Designs (read them first, they are the contract): `docs/desenho/M1.4.md`, `docs/desenho/M1.2.md`, `docs/desenho/M1.1.md`.
Never worktree, never copy the repo. Weights: `LYNX_MODEL_DIR=$PWD/models/all-MiniLM-L6-v2`.

## Increments, in this order. Stop after each one and paste the verification output.
1. **M1.4 (#50), default embedder = candle.** Implement exactly `docs/desenho/M1.4.md` (src/main.rs default,
   validation in `make_embedder`, `lynx: fatal:` exit 1, `--embedder ""` rejected, WARN line for explicit mock,
   README/onboarding examples pass `--embedder`). The acceptance tests already exist and are pending:
   `tests/aceitacao_m1_4.rs`. Make them pass and REMOVE their pending marker (ADR-0004); a marker left on a passing
   test fails the run. Verify: `cargo test --locked --test aceitacao_m1_4` and
   `LYNX_MODEL_DIR=... cargo test --locked --features candle --test aceitacao_m1_4`.
2. **M1.2 (#34), release workflow on tag.** Implement exactly `docs/desenho/M1.2.md` (workflow, `scripts/release/*.sh`,
   `--version`, candle build, SHA256SUMS, models/README.md in the package). Prove it with a local dry-run of the
   scripts (no tag, no push, no network). Verify: `actionlint`, `shellcheck scripts/release/*.sh`, the dry-run output.
3. **M1.1 (#33), README and CHANGELOG.** Implement exactly `docs/desenho/M1.1.md`; `0.1.0` stays Unreleased.
4. Full gate: `LYNX_MODEL_DIR=... bash scripts/check-all.sh` (exit 0) and `lint-here` (`LINT_HERE_EXIT=0`).

## Rules
Touch only the files the three designs name. No commit, no push, no tag, no `gh`, no network, no installs,
no `cargo update`. No `git reset/checkout/restore/stash/clean`. Never skip or weaken a test or a gate step.
Done = table `command -> real exit code`, `git diff --stat`, `git status -sb`, and what you did NOT verify.
