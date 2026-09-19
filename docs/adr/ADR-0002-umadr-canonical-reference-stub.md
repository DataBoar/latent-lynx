# ADR-0002 — UMADR canonical reference stub

- **Status:** Accepted
- **Date (UTC):** 2026-09-18
- **Authors:** Fabio Leitao
- **Deciders:** Fabio Leitao

## Context

This repository had two local ADRs (`ADR-0000`, `ADR-0001`) and no pointer to the
Data Boar **UMADR** constitution. Other satellites already ship this stub so an
agent working here can find house rules, metadata format, HITL rigor, and the
orthogonal priority axes without inventing a local scheme (latent-lynx#17).

## Decision

1. **Canonical UMADR regency** for this ecosystem is:
   - [data-boar ADR 0000](https://github.com/DataBoar/data-boar/blob/main/docs/adr/ADR-0000-project-origin-and-adr-baseline.md)
   - [data-boar ADR 0045](https://github.com/DataBoar/data-boar/blob/main/docs/adr/ADR-0045-adr-metadata-and-format-standardization.md)
   - [data-boar ADR 0079](https://github.com/DataBoar/data-boar/blob/main/docs/adr/ADR-0079-ecosystem-engineering-rigor-canon.md)
   - [data-boar ADR 0055](https://github.com/DataBoar/data-boar/blob/main/docs/adr/ADR-0055-orthogonal-priority-axes-anti-collision-contract.md)
   - [data-boar ADR 0061](https://github.com/DataBoar/data-boar/blob/main/docs/adr/ADR-0061-u-axis-issue-suborder-and-cross-milestone-gate.md)
   - [data-boar ADR 0092 (proposed, data-boar#1927)](https://github.com/DataBoar/data-boar/issues/1927) — PR batching is ecosystem law
1. This file is a **reference stub only** — link and comply; do not paste the full manifesto.
1. New ADRs here use four-digit names (`ADR-NNNN-kebab-synopsis.md`), English body text, and UMADR status values (**Proposed** until operator ratification).
1. Existing `ADR-0000` and `ADR-0001` remain as written (Portuguese bodies from genesis). Do not rewrite them in this change.

## Consequences

- Agents in this satellite can follow the same H/U/A/P/G/S/M axes as the flagship.
- When data-boar ADRs amend, update links if URLs change; substance follows the canonical repo.

## References

- GitHub [latent-lynx#17](https://github.com/DataBoar/latent-lynx/issues/17)
- Pattern: `homing-robin` `docs/adr/ADR-0002-umadr-canonical-reference-stub.md`
