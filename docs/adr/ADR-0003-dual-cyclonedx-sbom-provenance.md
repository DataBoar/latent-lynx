# ADR-0003 — Dual CycloneDX SBOM and build provenance (Rust, no container)

- **Status:** Accepted
- **Date (UTC):** 2026-10-02
- **Authors:** Fabio Leitao
- **Deciders:** Fabio Leitao

## Status history

- **2026-10-02:** Proposed — latent-lynx#21. Adapts data-boar ADR-0003 / data-boar#1950 and the dual-SBOM class already used in keen-platypus ADR-0010. This file is the plan. It does not add generators, workflows, or committed SBOM JSON. Do not self-accept.
- **2026-12-07:** Accepted by the operator (Fabio Leitao), answering question P2 of the plan: accepted as proposed. The answer is recorded in `docs/plano.md` (commit 4b76cb6, PR #30). Written here by the arquiteto-senior in task M2.1 (latent-lynx#36), which fulfils the Consequences line "stays Proposed until the operator writes Accepted". Amended the same day, after the operator's answer to P4 (see below).

## Amendment 2026-12-07 (P4: the published binary is built with `candle`)

The operator answered P4: "NADA de MOCK" — the GitHub Release publishes the real binary built with `--features candle` (ADR-0006). Item 3 below was written for the default build, without `candle`. For the published artifact, read it as follows:

- The runtime BOM (`sbom/sbom-runtime.cdx.json`) describes the binary the Release ships. Its feature set is `candle`, not the default.
- The `candle-*` crates and `tokenizers` that the `candle` feature links are part of what ships. They are in the application BOM through `Cargo.lock`, and the runtime BOM states the `candle` feature set that pulls them in.
- The model weights (`*.safetensors`) are still not components of either BOM. The Release does not ship them (ADR-0006), so this amendment does not invent that component.
- The default build without `candle` still exists for the CI and the tests (R5). It is not a distributable, so it gets no runtime BOM.

The text of items 1 to 8 is unchanged. Task M2.3 (latent-lynx#38) implements the runtime BOM with this feature set.

## Context

Latent Lynx is one Rust crate at the repository root (`Cargo.toml` + `Cargo.lock`). The distributable is the `latent-lynx` binary. There is no Dockerfile and no published image. Optional feature `candle` pulls MiniLM crates; default builds stay on `MockEmbedder`. Model weights (`*.safetensors`) are local files named in `models/README.md`, not Cargo packages, and are gitignored.

Issue #21 asks for the house supply-chain pair: a CycloneDX inventory of resolved dependencies, a second CycloneDX inventory of what is actually shipped, and provenance bound to commit, version, target/toolchain, and artifact digest. The operator comment on #21 names data-boar#1950 as the wrapper contract: local `generate-sbom`, `check-sbom`, and `emit-provenance` are the source of truth; CI and release call those wrappers; both CycloneDX files and any attestation evidence must be checkable against that commit, version, and digest.

data-boar ADR-0003 Phase B uses Syft on a container image. That phase does not apply here. data-boar ADR-0092 keeps OpenSSF Scorecard and GitHub-native release attestations as evidence, and forbids badges that claim a store of provenance the project cannot show. This crate has neither Scorecard nor a release attestation workflow today.

`Cargo.toml` sets `license-file = "LICENSE"`. That file is proprietary / all-rights-reserved until the Maestro license-model ADR is ratified. Dependency crates carry their own license metadata, or none.

## Decision

1. **Two CycloneDX documents, no third inventory.** Canonical paths, once phase 2 lands:
   - `sbom/sbom-application.cdx.json` — resolved dependency graph.
   - `sbom/sbom-runtime.cdx.json` — the distributable binary (name, version, target triple, feature set). Not a container. Not a Syft image BOM.
   SPDX JSON, GitHub dependency-graph SPDX, and a Syft document are out of scope. Do not commit a third BOM.

2. **Application BOM comes from `cargo cyclonedx` (crate `cargo-cyclonedx`) over `Cargo.lock`.** One tool reads the resolved graph, including transitive crates and optional crates the lockfile records (`candle-*`, `tokenizers` when locked). Phase 2 does not re-parse `Cargo.lock` in Python or YAML. `cargo-auditable` is not this emitter: it embeds a separate audit blob in the binary. It does not produce the CycloneDX files this ADR requires.

3. **Runtime BOM describes the binary this repo can build, not an image.** Component identity is package name `latent-lynx`, `package.version` from `Cargo.toml`, the target triple, and the feature set used for that artifact (default: no `candle`). SHA-256 of `target/.../latent-lynx` is not committed: `target/` is gitignored and the hash changes per build. `check-sbom` verifies the live hash only when that binary exists. Safetensors weights are not components of either BOM unless a later release issue ships them as versioned artifacts; this ADR does not invent that component.

4. **License fields are copied, never filled in.** The generator may pass through license metadata `cargo-cyclonedx` already reads from crate manifests. It must not invent an SPDX id for the root package or for a dependency that declares none. The root package stays `license-file` / proprietary until a ratified license ADR says otherwise.

5. **Deterministic committed JSON.** `cargo cyclonedx` writes a fresh `metadata.timestamp` and a random `serialNumber`. The generate wrapper pins or strips those volatile fields (and sorts components by name and version) before writing the two files, so a second run on the same lockfile and version matches byte for byte. Hand-editing either JSON is drift. `check-sbom` fails if a committed file is missing, is not `bomFormat: CycloneDX`, or differs from a fresh generate.

6. **Local provenance is evidence, not an attestation.** `emit-provenance` writes a JSON record (path fixed in phase 2, same role as data-boar `provenance-local.json`) with:
   - `git rev-parse HEAD`
   - `package.version`
   - toolchain: `rustc` release and host, `cargo` version, target triple
   - SHA-256 of both CycloneDX files
   - SHA-256 of the built binary when the file exists; omission is explicit, not a zero hash
   - `signed_slsa: false` always on this record
   When `GITHUB_SHA` is set it must equal HEAD; otherwise emit fails. The record does not claim Sigstore, SLSA Build level, or a signed DSSE bundle.

7. **Signed attestation only with a bundle.** A later release workflow may run SHA-pinned `actions/attest-build-provenance` and store the in-toto bundle next to the release. Until that file exists, docs and CLI output must not say the build is attested. Verifying a bundle is a separate step from `check-sbom`. Local generate must not require a signature. No paid GHAS, CodeQL, or Scorecard expansion in this ADR.

8. **Wrappers, then CI.** Phase 2 adds `scripts/generate-sbom.sh`, `scripts/check-sbom.sh`, and `scripts/emit-provenance.sh`. `scripts/check-all.sh` and any workflow call those scripts. Workflow YAML does not grow a second CycloneDX recipe.

### Failure states (phase 2 must implement these)

| Condition | Result |
| --- | --- |
| Either CycloneDX file missing or `bomFormat` is not CycloneDX | `check-sbom` non-zero |
| Committed application BOM ≠ regenerate from current `Cargo.lock` | `check-sbom` non-zero (stale) |
| Committed runtime BOM ≠ regenerate for name/version/target/features | `check-sbom` non-zero (stale) |
| Binary present and its SHA-256 ≠ the hash `check-sbom` recomputes for that path | `check-sbom` non-zero |
| Provenance `signed_slsa` is anything but `false` | emit/verify non-zero |
| `GITHUB_SHA` set and ≠ `git rev-parse HEAD` | emit non-zero |
| Attestation required and the bundle is absent, or a subject digest ≠ the named file | verify non-zero |
| Attestation not required and no bundle on disk | success; record stays unsigned |

## Consequences

- Dependency changes update `Cargo.lock` and then `sbom/sbom-application.cdx.json` via the wrapper. The runtime file changes when version, target, or feature set changes.
- Operators can answer “which crates were locked for this commit?” without treating the binary hash as a committed constant.
- A laptop run never mints a signed attestation. Release attestation stays a GitHub OIDC job that does not exist yet.
- This ADR stays **Proposed** until the operator writes Accepted. Phase 2 (scripts, committed BOMs, gate hook) is a later change on this decision, not part of the ADR commit.

## References

- [latent-lynx#21](https://github.com/DataBoar/latent-lynx/issues/21)
- [data-boar#1950](https://github.com/DataBoar/data-boar/issues/1950) — wrapper contract
- [data-boar ADR-0003](https://github.com/DataBoar/data-boar/blob/main/docs/adr/ADR-0003-sbom-roadmap-cyclonedx-then-syft.md)
- [data-boar ADR-0092](https://github.com/DataBoar/data-boar/blob/main/docs/adr/ADR-0092-build-provenance-scorecard-and-github-release-attestations.md)
- [keen-platypus ADR-0010](https://github.com/DataBoar/keen-platypus/blob/main/docs/adr/ADR-0010-dual-cyclonedx-sbom-provenance.md)
