# F0.3 — make the `candle` feature compile and be gated (DataBoar/latent-lynx#46)

Branch: `tarefa/F0.3-candle-gate` (already checked out in the canonical clone). Never worktree, never copy the repo.

## Goal
The `candle` feature (real MiniLM embedder) is what we ship. Today nothing compiles it, and it is broken:
`cargo check --all-targets --features candle` fails in `tests/quati_candle_e2e.rs` because the test still uses the
old API of `latent_lynx::store::upsert` and `QueryHitRow` (changed in PR #22). The current API is in `src/store.rs`
(`pub fn upsert(conn, doc: &DocumentUpsert, embedding: &[f32])` at line 165; `QueryHitRow` at line 24).

## Steps (one at a time; stop and show output after each)
1. Run `cargo check --all-targets --features candle --locked` and paste the failing output (this is the red).
2. Fix `tests/quati_candle_e2e.rs` to the current store API. Do not change `src/store.rs` behaviour.
3. Gate the feature without model weights:
   - `scripts/check-all.sh`: add `cargo check --all-targets --features candle --locked` and
     `cargo clippy --all-targets --features candle --locked -- -D warnings` (tests that need `LYNX_MODEL_DIR`
     must skip cleanly when it is unset, as they do today; do not weaken any existing step).
   - `.github/workflows/ci.yml`: the same two steps, after the existing clippy step.
4. Dependencies: `cargo update -p pin-project-lite -p yoke-derive` (both versions in the lock were yanked), and
   align `tokenizers` in `Cargo.toml` from 0.22 to 0.23 so the lock has a single tokenizers version
   (candle-core 0.11.1 already brings 0.23.2). Fix compile errors from that bump in `src/embed.rs` only if needed.
5. Run the full gate: `scripts/check-all.sh` (must exit 0) and `lint-here` (paste `LINT_HERE_EXIT=0`).
   If `LYNX_MODEL_DIR` is available locally, also run `cargo test --features candle --test minilm_parity`.

## Files you may touch
`tests/quati_candle_e2e.rs`, `scripts/check-all.sh`, `.github/workflows/ci.yml`, `Cargo.toml`, `Cargo.lock`,
and `src/embed.rs` only for the tokenizers 0.23 API. Nothing else. Do not touch `osv-scanner.toml` or `deny.toml`.

## Hard rules
No commit, no push, no network beyond what `cargo` needs from the local registry cache, no `gh`, no installs.
No `git reset/checkout/restore/stash/clean`. Never skip, ignore or delete a test to get green.

## Done =
A table `command -> real exit code`, the red output from step 1, `git diff --stat`, `git status -sb`,
and what you did NOT verify.
