# F0.5 + F0.6 — CI and gate hygiene (DataBoar/latent-lynx#49 and #53), one branch, one PR

Branch: `tarefa/F0.5-F0.6-gate-hygiene` (already checked out in the canonical clone). Never worktree, never copy the repo.

## Goal
1. **F0.5 (#49):** docs-only pushes must not spend CI minutes. In `.github/workflows/ci.yml` and
   `.github/workflows/osv-scanner.yml`, add to the `push` trigger:
   `paths-ignore: ["docs/**", ".claude/agent-memory/**"]`. Do NOT add it to `pull_request` (PRs keep full CI).
   Also fix the stale comment in `scripts/check-all.sh` that still says there is no deny.toml ("SEM deny.toml");
   deny.toml exists.
2. **F0.6 (#53):** tests that need the model weights (`tests/minilm_parity.rs`, `tests/quati_candle_e2e.rs`)
   pass silently when `LYNX_MODEL_DIR` is unset. A skip is not a pass. In `scripts/check-all.sh`, when
   `LYNX_MODEL_DIR` is unset or not a directory, print a yellow line
   `cargo test (candle, pesos): LYNX_MODEL_DIR ausente — nao verificado (isto NAO e aprovacao)`
   (same style as the existing cargo deny "nao verificado" line). When it is set, run
   `cargo test --features candle --locked --test minilm_parity --test quati_candle_e2e` as a real `_run` step.

## Steps (one at a time; show output after each)
1. Run `bash scripts/check-all.sh` without `LYNX_MODEL_DIR` and show there is no "nao verificado" line for the
   weight tests today (the red for F0.6).
2. Implement F0.6 in `scripts/check-all.sh`. Show the yellow line without the env var, and the real test step
   with `LYNX_MODEL_DIR=$PWD/models/all-MiniLM-L6-v2` (the weights are in the clone).
3. Implement F0.5 (paths-ignore + the comment fix). Run `actionlint` on both workflows.
4. Run `lint-here` (paste `LINT_HERE_EXIT=0`) and the full gate with the weights:
   `LYNX_MODEL_DIR=$PWD/models/all-MiniLM-L6-v2 bash scripts/check-all.sh` (must exit 0).

## Files you may touch
`.github/workflows/ci.yml`, `.github/workflows/osv-scanner.yml`, `scripts/check-all.sh`. Nothing else.

## Hard rules
No commit, no push, no network, no `gh`, no installs, no `cargo update`.
No `git reset/checkout/restore/stash/clean`. Never skip, ignore or delete a test or a gate step.

## Done =
A table `command -> real exit code`, the before/after output of step 1-2, `git diff --stat`, `git status -sb`,
and what you did NOT verify.
