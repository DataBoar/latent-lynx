---
name: aceitacao-rust-caixa-preta
description: Convenções e armadilhas da aceitação caixa-preta do latent-lynx (Rust, binário via CARGO_BIN_EXE, marca pendente do ADR-0004)
metadata:
  type: project
---

Aceitação em `tests/aceitacao_<id>.rs`, só pelo binário (`env!("CARGO_BIN_EXE_latent-lynx")`); marca de pendente é `#[should_panic(expected="PENDENTE[<ID>]")]` + `comum::pendente` (docs/arquitetura.md). Não há Docker: roda com `cargo test --locked --test aceitacao_<id>`; gate é `scripts/check-all.sh`.

- Desde a M1.4 o embedder padrão é `candle`: todo teste sem pesos passa `--embedder mock` explícito.
- Teste que afirma a recusa do build SEM candle precisa de `#[cfg(not(feature = "candle"))]`: o release CI roda `cargo test --features candle` em todos os alvos.
- `stale_index` não é provocável pela CLI com features padrão (o candle recusa antes de abrir o índice); o desenho aceita cobrir só `missing_index_manifest` e citar o teste de unidade em `src/store.rs`.
- `--max-record-bytes` conta a newline da linha; deixe folga ao montar a linha "válida" (a 1ª sondagem da M1.1 deu falso achado por isso).
- Quando o desenho diz "verde contra o main, sem pendente" (ex.: M1.1), não usar a marca, mesmo que a skill preparar-testes fale em pendentes.

**Why:** lições da M1.1 (#33), 2026-12-08. **How to apply:** ao preparar a aceitação de qualquer tarefa deste repo.
