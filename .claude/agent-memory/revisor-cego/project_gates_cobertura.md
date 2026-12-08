---
name: project-gates-cobertura
description: O que o CI e o check-all do latent-lynx não cobrem (feature candle, scripts de release) e onde ficam os documentos de plano
metadata:
  type: project
---

O CI (`.github/workflows/ci.yml`) roda `check` e `clippy` com `--features candle` desde a F0.3 (PR #54), mas o `cargo test` com `candle` não roda em gate remoto nenhum. No `scripts/check-all.sh`, ele só roda quando há `LYNX_MODEL_DIR`. O D1.4-6 e os braços `candle` dos testes de aceitação só rodam no release (tag) ou à mão. O `scripts/release/test.sh` roda só no `check-all`, não no CI.

**Why:** pela P4, o binário publicado é o `candle`. Uma mudança no caminho `candle` passa verde no CI sem ser testada. No PR #45, o candle-core 0.11.1 trouxe o tokenizers 0.23, que conviveu com o 0.22 até a F0.3 unificá-lo.

**How to apply:**
- Num PR que mexa no `candle`, em `src/embed.rs` ou na CLI, rode uma vez `cargo test --locked --features candle --lib --test <afetados>`, sem pesos, e confira as dependências reversas no `Cargo.lock`.
- Num teste que se pula sozinho (pesos, binário real), confira se o pulo aparece como "não verificado" e se o caminho procurado é o que o build de fato gera. O D1.2-11c procurava `target/release`, mas o release gera `target/<triple>/release`.
- `docs/plano.md` e `docs/operacao.md` já existiram só no branch `origin/pm/plano-inicial`. Antes de citar esses arquivos, confira onde estão agora.
