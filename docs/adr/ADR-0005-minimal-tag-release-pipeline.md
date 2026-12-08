# ADR-0005 — Minimal tag-triggered release pipeline

- **Status:** Proposed
- **Date (UTC):** 2026-12-07
- **Authors:** arquiteto-senior (agent)
- **Deciders:** pending operator ratification

## Status history

- **2026-12-07:** Proposed — latent-lynx#48 (task F0.4). Consolidates the decisions proposed in the designs of tasks M1.1 (DM1.1-a) and M1.2 (DM1.2-a to DM1.2-d), PR #47, issues #33 and #34.

## Context

Version 0.1.0 (issue #26) needs a release that builds the binary from a tag, with checksums and SHA-pinned Actions (R4), and a version in `Cargo.toml` equal to the tag (R2). The repository has no release workflow today.

## Decision

1. **The workflow publishes the Release itself** (DM1.2-a), with the runner's `gh`, without a new Action and without overwriting an existing Release. The binary does not pass through anyone's machine between the build and the Release.
2. **Release logic lives in `scripts/release/*.sh`** (DM1.2-b), tested locally and by `scripts/check-all.sh`. The workflow YAML only orchestrates. This is the same wrapper pattern as ADR-0003.
3. **The runner (`ubuntu-24.04`) and the Rust toolchain (`1.100.1`) are pinned** in the release workflow (DM1.2-c). Raising the toolchain re-runs the design's toolchain check (D1.2-1).
4. **`vX.Y.Z-rc.N` tags are pipeline test pre-releases** (DM1.2-d), published as prerelease and never as Latest. Only `vX.Y.Z` and `vX.Y.Z-rc.N` are accepted. Anything else fails before the build.
5. **The CHANGELOG section stays `Unreleased` until the cut** (DM1.1-a). The builder dates it with the tag date in the cut task (M1.3), and the release workflow refuses a final tag whose CHANGELOG section has no date. Release candidates do not need a date.

## Consequences

- The trigger is only `push` of `v*` tags: no extra CI minutes on branches or PRs.
- A partial upload leaves an incomplete Release, and a re-run fails because the Release exists. Recovery (a person deletes the Release, not the tag, and re-runs) is documented in `docs/ops/RELEASE.md` (M1.2).
- `ci.yml` still uses unpinned `stable`. A toolchain divergence shows up only when the tag builds.
- The binary built on `ubuntu-24.04` (glibc 2.39) may not run on older glibc. This is not tested and is documented as a limitation.
- What the binary contains (feature set) is ADR-0006.

## References

- latent-lynx#26, #33, #34, #48; PR #47 (`docs/desenho/M1.1.md`, `docs/desenho/M1.2.md`)
- ADR-0003 (wrappers before CI)
