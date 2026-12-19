# ADR-0010 — Runtime SBOM: executable identity, committed without digest, release copy with digest

- **Status:** Accepted
- **Date (UTC):** 2026-12-18
- **Authors:** arquiteto-senior (agent)
- **Deciders:** the operator (chat, 2026-12-18), including the reading of T2.2

## Status history

- **2026-12-18:** Proposed in the M2.3 design (`docs/desenho/M2.3.md`, latent-lynx#38).
- **2026-12-18:** Accepted by the operator.

## Context

ADR-0003 item 3 (accepted, P2, amended by P4) defines `sbom/sbom-runtime.cdx.json` as the distributable binary: name, version, target triple and feature set, which is `candle` for the published binary (ADR-0006). The same item says the binary SHA-256 is not committed, because `target/` is gitignored and the hash changes per build. Plan test T2.2 asks that the binary SBOM "points to the artifact digest". Both must hold.

The Release ships one tarball per target with the `latent-lynx` executable inside, and `SHA256SUMS` over the tarball (M1.2). The weights are never shipped.

## Decision

1. **Document built by the wrapper.** `scripts/generate-sbom.sh` writes a CycloneDX 1.5 document with `jq`, without `cargo-cyclonedx`. The subject is `metadata.component`: `type: application`, `name: latent-lynx`, `version` from `Cargo.toml`, `bom-ref: latent-lynx@<version>`, and two properties, `cdx:rustc:sbom:target:triple` and `latent-lynx:cargo:features`. No `components`, no `licenses`, no `serialNumber`, no `metadata.timestamp`. The crates that `candle` links are in the application BOM (ADR-0009).
2. **Committed file without digest; release copy with digest.** The committed `sbom/sbom-runtime.cdx.json` has no hash. A release mode (`--release-binary <bin> --output <file>`) writes the same document plus `metadata.component.hashes` with the SHA-256 of the `latent-lynx` executable. Removing that one field gives the committed file byte for byte. The digest is of the executable, not of the tarball; the tarball digest is already in `SHA256SUMS`, and the executable inside the tarball has the same bytes.
3. **One source for target and features.** The wrapper holds `RUNTIME_TARGET=x86_64-unknown-linux-gnu` and `RUNTIME_FEATURES=candle`. A test checks them against `.github/workflows/release.yml`.
4. **Release mode needs no SBOM tool.** It needs `jq`, `cargo metadata` (offline, `--no-deps`) and `sha256sum`, so the release runner does not install `cargo-cyclonedx`.

## Consequences

- T2.2 is satisfied by the release copy, and ADR-0003 item 3 still holds for the committed file.
- Publishing the release copy and binding it to provenance is task M2.4, which also changes the M1.2 rule that the Release has no other file.
- Another published target means one runtime BOM per target, and this ADR is revised.
- The operator confirmed the reading of T2.2 (digest in the release copy, of the executable) on 2026-12-18. Another reading would have changed item 2 and needed an ADR-0003 amendment.

## References

- [ADR-0003](ADR-0003-dual-cyclonedx-sbom-provenance.md)
- [ADR-0006](ADR-0006-published-binary-built-with-candle.md)
- [ADR-0009](ADR-0009-application-sbom-generation-parameters.md)
- [latent-lynx#38](https://github.com/DataBoar/latent-lynx/issues/38)
