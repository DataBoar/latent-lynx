---
name: consumidores-cli-latent-lynx
description: Quem chama o binário latent-lynx no keen-platypus e como; conferir antes de mudar flag, padrão ou mensagem da CLI
metadata:
  type: project
---

Mudar a CLI do latent-lynx (padrão de flag, mensagem, exit) atinge dois chamadores no keen-platypus (clone em ~/Projects/dev/keen-platypus):
- `kp-lynx-query` (`fpc/common/kplynxquery.pas`): sempre passa `--embedder` (env `KP_LYNX_EMBEDDER`, `mock` se vazia), nunca `--model-dir`.
- `kp-striker` (`go/kp-striker/kp_striker.go`, `logSarifToLynx`): roda só `--db` com stdin, sem `--embedder`; falha tratada como melhor esforço.

**Why:** no desenho da M1.4 (2026-12-07, PR #55), o padrão `candle` quebrava o kp-striker sem ninguém ter notado; virou pedido de tarefa cross-repo ao PM.
**How to apply:** antes de desenhar mudança de CLI, `git grep` no `origin/main` do keen-platypus por `KP_LYNX`, `latent-lynx` e `exec.Command`; listar o impacto em Riscos e pedir a tarefa lá.

Também: o clone canônico é compartilhado e outros agentes fazem `fetch`, então o `origin/main` muda no meio da sessão. Confira o diff do PR com `git diff --name-only origin/main...<sha>` (três pontos), não com dois.
