# Candidate adapter: local CVE / advisory corpus

- **Issue:** [#5](https://github.com/DataBoar/latent-lynx/issues/5)
- **Status:** **Deferred** (operator evaluation, this PR — not an implementation)

## Need

Air-gapped “what does this look like?” lookup for CVE/advisory text, opposite of a
live web search. Lynx already does local embeddings + sqlite-vec.

## Decision now

Do **not** add a third adapter in code. Unresolved: NVD dump vs a smaller curated
feed, and corpus size vs MiniLM MVP. The source-agnostic ingest (`{excerpt,id}`)
from issue #2 is the right *shape* if this returns later; Quati remains adapter #1.

Revisit when a concrete corpus and license/ToS path exist. Cross-ref:
`herding-vicuna` (tool-call dispatch — different problem).
