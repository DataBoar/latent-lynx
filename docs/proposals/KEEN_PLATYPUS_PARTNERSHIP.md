# Partnership: Keen Platypus retrieval over finding history

- **Issue:** [#10](https://github.com/DataBoar/latent-lynx/issues/10)
- **Status:** **Accepted as direction, implementation deferred**

## Decision

Latent Lynx **will** serve Keen Platypus as a retrieval client when KP artifacts
are excerpts with ids — same Unix pipe as Quati JSONL, now via the agnostic
contract (issue #2), not a parallel envelope. Provenance payload should follow
`data-boar-sdk` envelope work (`data-boar-sdk#7` / `#44`), not a Lynx-only schema.

## Not in this PR

- No KP-specific parser or SARIF importer
- No confirmation that KP markdown/SARIF already matches Quati extractors
  (that is a Quati/KP slice first)

Lynx stays air-gapped / no LLM / no per-call cost — that is the reason the
partnership fits. Implement when KP has a stable excerpt export.

Cross-ref: `DataBoar/keen-platypus#52`.
