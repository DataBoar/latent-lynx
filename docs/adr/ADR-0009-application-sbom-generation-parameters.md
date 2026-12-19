# ADR-0009 — Application SBOM: pinned generator, full lockfile scope, and normalization

- **Status:** Accepted
- **Date (UTC):** 2026-12-18
- **Authors:** arquiteto-senior (agent)
- **Deciders:** the operator (chat, 2026-12-18)

## Status history

- **2026-12-18:** Proposed in the M2.2 design (`docs/desenho/M2.2.md`, latent-lynx#37).
- **2026-12-18:** Accepted by the operator.
- **2026-12-19:** Amended by the arquiteto-senior (agent) after the review of latent-lynx PR #63 (see below). The operator's acceptance covers the text of 2026-12-18; the amendment is reported to the operator in that PR.

## Amendment 2026-12-19 (root identifier; premises executed)

The review of PR #63 reproduced a defect in item 3, and the premises below were executed on this host on 2026-12-19 (`cargo-cyclonedx` 0.5.10, cargo 1.100.1).

- **Root identifier.** Cargo writes the root `PackageId` as `path+file://<dir>#<version>` when the folder name equals the package name, and as `path+file://<dir>#<name>@<version>` otherwise. Rewriting `file://<dir>` to `file://.` leaves that difference, so the same commit gave a different file per clone folder name (3 lines differ). Read the path rewrite of item 3 as follows:
  1. the root id is the `resolve.root` of the `cargo metadata --locked --offline` call that checks the lockfile; it is the exact string the tool writes, also when the path goes through a symlink (cargo keeps the logical path);
  2. every occurrence of that id in any string becomes `path+file://.#<name>@<version>`;
  3. only then is any remaining `file://<workspace_root>` rewritten to `file://.`;
  4. the wrapper fails if any string still contains the workspace root.
  Tested: the same minimal crate in a folder named after the package, in a folder with another name and through a symlink gives three identical files with no path in any string.
- **Premises executed.** The Context list below, read from source, holds when executed: no `serialNumber` and a 1970 `metadata.timestamp` with `SOURCE_DATE_EPOCH=0`; the root `bom-ref` carries the absolute path; `metadata.tools` records 0.5.10; the output is written next to `Cargo.toml`; the root `license-file` gives a license named `Unknown` with the text attached; on this repository, 201 components with `--all-features` (the `candle-*` crates and `tokenizers` included) and 58 without. The sentence "These are read from source, not yet executed on this host" no longer holds.

The text of items 1 to 6 is unchanged.

## Context

ADR-0003 (accepted, P2) requires `sbom/sbom-application.cdx.json` from `cargo cyclonedx` over `Cargo.lock`, deterministic byte for byte, with the optional crates the lockfile records. It leaves the tool version, the flags and the normalization to phase 2.

Reading the `cargo-cyclonedx` 0.5.10 source (`generator.rs`, `purl.rs`, `cli.rs`, 2026-12-18) shows:
- without feature flags it resolves only the default features and the host target, so the `candle-*` crates and `tokenizers` would be missing and the file would depend on the machine;
- with `SOURCE_DATE_EPOCH` set it omits `serialNumber` and writes that epoch as `metadata.timestamp`;
- the root component `bom-ref` is the cargo `PackageId`, which holds the absolute path of the checkout;
- `metadata.tools` records the tool version;
- dev-dependencies are filtered out; packages are ordered by `PackageId`;
- the output file is always written next to `Cargo.toml`;
- a package with only `license-file` gets a license named `Unknown` with the file text attached, with no SPDX id.

These are read from source, not yet executed on this host. Design step D2.2-1 confirms them first.

## Decision

1. **Pinned tool.** `cargo-cyclonedx` 0.5.10, JSON, CycloneDX 1.5. `scripts/generate-sbom.sh` refuses any other version (exit 1), because the version is part of the output.
2. **Full lockfile scope.** The application BOM uses `--all-features --target all`: every crate the lockfile resolves for any target and feature, without dev-dependencies. What the shipped binary links (target and feature set) is the runtime BOM's job (ADR-0010).
3. **Normalization in the wrapper.** `SOURCE_DATE_EPOCH=0`, and `serialNumber` deleted anyway; `metadata.timestamp` deleted (a 1970 date would be false data); every `file://<absolute manifest dir>` rewritten to `file://.`; `components` sorted by name and version, `dependencies` by `ref`, each `dependsOn` sorted; keys sorted, two-space indent, trailing newline. Generation runs `--locked` and offline and writes atomically; the tool's side file next to `Cargo.toml` is always removed.
4. **Offline schema validation.** The CycloneDX 1.5 JSON schemas are vendored under `scripts/sbom/schema/` and checked with Python `jsonschema` in the tests only. No network. Tested on 2026-12-18 (jsonschema 4.19.2, socket blocked): the local `$ref`s resolve through a `referencing.Registry`.
5. **License pass-through as the tool emits it.** The root `Unknown` license with attached text satisfies ADR-0003 item 4 (no invented SPDX id) and is kept.
6. **osv-scanner reads the committed BOM.** `osv-scanner scan source -r` picks up `*.cdx.json`, and the root `osv-scanner.toml` does not apply to files in `sbom/` (tested on 2026-12-18 with 2.6.0: RUSTSEC-2024-0436 reported, exit 1). Both `scripts/check-all.sh` and `.github/workflows/osv-scanner.yml` pass `--config=osv-scanner.toml`, so the recorded exception stays in one file. `sbom/` is not excluded from the scan.

## Consequences

- The same commit gives the same file on any machine with the pinned tool. A tool upgrade is a design change and regenerates the file.
- The application BOM lists crates that only other targets use (`windows-sys`, for example). This is intended: it answers "which crates were locked for this commit?".
- Developers need `cargo-cyclonedx` 0.5.10 and `jq` locally. `scripts/check-all.sh` reports the tool as missing, never as passed.
- The CI does not install the tool. The gate stays local (`check-all.sh`), as ADR-0003 says.

## References

- [ADR-0003](ADR-0003-dual-cyclonedx-sbom-provenance.md)
- [latent-lynx#37](https://github.com/DataBoar/latent-lynx/issues/37)
- [cargo-cyclonedx 0.5.10 source](https://github.com/CycloneDX/cyclonedx-rust-cargo/tree/cargo-cyclonedx-0.5.10/cargo-cyclonedx/src)
