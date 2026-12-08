# Outline de brown-bag — Latent Lynx (~30 minutos)

**Público:** Engenheiros em retrieval, glue RAG local ou integração Keen Platypus.  
**Objetivo:** Mostrar o que o Lynx faz de fato (só recuperação, sqlite-vec local), rodar ao vivo e fixar limites honestos.  
**Prep do facilitador:** Ler [`docs/onboarding.pt_BR.md`](../onboarding.pt_BR.md); build Rust ok; DB em `/tmp/lynx-brownbag.db`.

---

## 0. Título e enquadramento (2 min)

- **Título:** “Recuperação local sem brain — Latent Lynx no roster”
- **Frase:** excertos JSONL → embeddings → sqlite-vec → hits JSON KNN; **sem geração de texto** ([`DOUTRINA.md`](../../DOUTRINA.md) §3).
- **Fora de hoje:** classificação PII (Boar), loops agênticos (Zero), DB vetorial na nuvem ([`DOUTRINA.md`](../../DOUTRINA.md) §§4, 7).

**Pergunta de discussão:** Em que ponto do fluxo vocês já exportam “o repo inteiro” para um modelo externo?

---

## 1. Problema e lugar no roster (5 min)

Pontos ([`README.md`](../../README.md), [`docs/adr/ADR-0000`](../adr/ADR-0000-genesis-and-repo-origin.md)):

- Indexa uma vez, consulta local — soberania, custo, privacidade.
- Pipe Unix: Quati (adapter opcional) → Lynx → consumidor (ex.: `kp-lynx-query`).
- **Classificar ≠ recuperar:** findings do Boar vs vetores do Lynx — missões distintas.

**Pergunta:** O que quebra se embeddings fossem acopladas ao script de inventário?

---

## 2. Arquitetura (5 min)

Quadro do pipeline ([`docs/onboarding.pt_BR.md`](../onboarding.pt_BR.md)):

| Etapa | Código |
|-------|--------|
| Ingestão JSONL + skips | [`src/input.rs`](../../src/input.rs), [`src/quati.rs`](../../src/quati.rs) |
| trait `Embedder` | [`src/embed.rs`](../../src/embed.rs) — `MockEmbedder` vs `CandleEmbedder` |
| sqlite-vec + manifesto | [`src/store.rs`](../../src/store.rs) |
| Modos do CLI | [`src/main.rs`](../../src/main.rs) — `run_index` / `run_query` |

**Bandeira honesta:** build default = **mock** (vetor por hash, não MiniLM semântico) ([`CHANGELOG.md`](../../CHANGELOG.md)).

**Pergunta:** Mock basta para quê (CI, contrato) vs quando precisam de `--features candle`?

---

## 3. Demo ao vivo — mesmos comandos do onboarding (10 min)

Na raiz do crate; narrar stderr vs stdout.

```bash
rm -f /tmp/lynx-brownbag.db

cargo run -- --embedder mock --input fixtures/sample.jsonl --db /tmp/lynx-brownbag.db

cargo run -- --embedder mock --db /tmp/lynx-brownbag.db --query "hello lynx sample" --top-k 3
```

Batidas esperadas:

- `accepted=2 stored=2` — só linhas `EXCERPT_OK` em [`fixtures/sample.jsonl`](../../fixtures/sample.jsonl).
- Primeiro hit tende a ser `a.txt` para essa query com mock (teste em [`src/store.rs`](../../src/store.rs)).
- `contract_version` / `kind` — contrato para consumidores ([`docs/ops/QUERY_AND_INDEX_MANIFEST.md`](../ops/QUERY_AND_INDEX_MANIFEST.md)).

Opcional (só se pesos já estiverem no disco): citar `cargo run --features candle -- --embedder candle --model-dir …` — **sem** demo de download; regra air-gap ([`src/embed.rs`](../../src/embed.rs)).

**Pergunta:** Quem parseia o stdout hoje e o que quebra se esperarem array cru?

---

## 4. Primer de RAG ancorado no Lynx (5 min)

- RAG = recuperação + geração.
- Lynx = **só metade recuperação**; geração fora de escopo ([`CHANGELOG.md`](../../CHANGELOG.md)).
- LLM hipotético só veria `hits[].excerpt` — decisão do operador, não do Lynx.

**Pergunta:** Redação antes do índice vs na consulta? (Ameaça do store: [`README.md`](../../README.md) § Ameaça do store.)

---

## 5. Contratos, índice stale e limites (3 min)

- Manifesto divergente → `stale_index:*` ou `missing_index_manifest` ([`src/store.rs`](../../src/store.rs) `check_index_fresh`).
- `--allow-stale-index` = laboratório (WARN no stderr).
- v0.1.0: sem suíte de qualidade de retrieval; paridade MiniLM = um canário ([`CHANGELOG.md`](../../CHANGELOG.md)).

**Pergunta:** CI com mock e produção com candle — quando faz sentido?

---

## 6. Contribuição e gate (2 min)

- Gate local: `scripts/check-all.sh` ([`README.md`](../../README.md) § Gate local).
- ADRs de stack: [`docs/adr/ADR-0001`](../adr/ADR-0001-language-and-ml-stack.md).
- Agentes: thread GitHub completo antes de `Closes` — [`AGENTS.md`](../../AGENTS.md).

**Fechamento:** [`docs/onboarding.pt_BR.md`](../onboarding.pt_BR.md) para repetir sozinho.

---

## O que **não** entra nesta sessão (dizer em voz alta)

- Deck completo, quiz ou script slide a slide (só outline, issue #28).
- Provisionar pesos candle (`models/README.md`) sem bundle já local.
- SBOM/proveniência ([`docs/adr/ADR-0003`](../adr/ADR-0003-dual-cyclonedx-sbom-provenance.md)) — outra conversa.

Versão em inglês: [`docs/training/BROWN_BAG_OUTLINE.md`](BROWN_BAG_OUTLINE.md).
