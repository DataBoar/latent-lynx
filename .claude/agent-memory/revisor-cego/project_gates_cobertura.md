---
name: project-gates-cobertura
description: O que o CI e o check-all do latent-lynx não cobrem (feature candle) e onde ficam os documentos de plano
metadata:
  type: project
---

O CI (`.github/workflows/ci.yml`) e o `scripts/check-all.sh` compilam e testam só o build padrão, sem `--features candle`. A paridade (`tests/minilm_parity.rs`, que exige `candle` e os pesos) também não roda em gate nenhum. Em 2026-12-07, a tarefa F0.3 do plano foi criada para pôr a `candle` no gate.

**Why:** pela P4 do plano, o binário publicado é o `candle`. Uma atualização de candle, tokenizers ou zip passa verde no CI sem que o caminho que vai para produção seja compilado. Foi o que aconteceu no PR #45, com o candle-core 0.11.1 trazendo o tokenizers 0.23 junto com o 0.22 direto do projeto.

**How to apply:** num PR que mexa em dependências do `candle` ou em `src/embed.rs`, trate "compila com `--features candle`" como afirmação não verificada até a F0.3 estar no `main`, e confira as dependências reversas no `Cargo.lock` em vez de confiar na descrição do PR. Até a data acima, `docs/plano.md` e `docs/operacao.md` existiam só no branch `origin/pm/plano-inicial`, e o `docs/decisoes.md` não existia. Antes de citar esses arquivos, confira onde estão agora.
