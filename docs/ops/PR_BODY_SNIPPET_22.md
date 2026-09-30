# Paste into PR body (latent-lynx#22)

## Coordination follow-up (out of scope for this PR)

**Keen Platypus `kp-lynx-query`** still expects the legacy `--query` shape (`[{ "path", "distance" }]`). This PR ships **`contract_version` / `lynx_query_hits`** with rich hits (`id`, `excerpt`, `score`, `locator`, …) and index manifest + stale detection. KP needs a dedicated update to parse the new envelope — track on KP side; do not block Lynx #22 on KP merge order.
