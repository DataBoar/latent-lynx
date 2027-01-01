# ADR-0012: `path`/`id` is an opaque identifier, bounded and free of control characters

- **Status:** Accepted
- **Date (UTC):** 2026-12-30
- **Authors:** Jcode (agent), at the operator's request
- **Deciders:** the operator (chat, 2027-01-01)

## Status history

- **2026-12-30:** Proposed, with the implementation in the same PR so the operator can judge both.
- **2027-01-01:** Accepted by the operator.

## Context

latent-lynx#83 reports that `path`/`id` is stored and returned without validation, and that a consumer that opens it as a file is exposed to path traversal. It suggests a length cap, rejecting `..` and absolute paths, an allowlist of characters, and documenting the field as an identifier.

Lynx never opens that path. And two of the suggestions would refuse valid input:

- carrion-crow writes the absolute path of the incident in `path` (`ConvertTo-LynxJsonl.ps1`), and the Quati adapter falls back to `fullName`;
- the namespace prefix recommended in latent-lynx#20 (`kp:<hash>:<path>`) uses `:`, and file names in Portuguese use accents and spaces.

Control characters are different. They forge lines on stderr and in the terminal of whoever reads the hits, and a tab or a newline makes the lines behind `source_fingerprint` ambiguous.

## Decision

1. `path`/`id` is an opaque identifier. Lynx returns it exactly as it came.
2. A record is skipped, with a reason on stderr, when the value is longer than 4096 bytes or has a control character (Unicode `Cc`). This holds for the core contract and for the Quati adapter.
3. Absolute paths, `..`, `:`, spaces and non-ASCII letters stay valid.
4. A consumer that opens a file from a hit resolves the value and checks it against its own root first. The README says so.

## Consequences

- The traversal risk of latent-lynx#83 stays with the consumer, now in writing. If the operator prefers to refuse `..` or absolute paths, carrion-crow has to migrate first.
- A Linux file name with a newline or a tab is legal and is now skipped.
- Records already stored are not checked again.

## References

- latent-lynx#83, #20, #75; `src/input.rs` (`check_path`)
