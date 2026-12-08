---
name: project-estado-lynx
description: Estado do plano do latent-lynx: entregas M1 a M4, aprovado em 2026-12-07 e perguntas P1 a P3 em aberto
metadata:
  type: project
---
Plano criado em 2026-12-07 a partir das issues #20, #21, #25 e #26. Neste projeto, o "cliente" é o próprio operador (Fabio).
- Entendimento (M1 versão 0.1.0, M2 SBOMs, M3 ingest e digest Tortoise, M4 avaliação do Squirrel) aprovado no chat em 2026-12-07.
- Plano APROVADO pelo operador em 2026-12-07 (PDF `docs/visao-projeto-2026-12-07.pdf`). O operador mandou mesclar com `merge-green DataBoar/latent-lynx#<n>`.
- `docs/operacao.md`: modo autônomo; o `main` exige PR e commit assinado (o PM assina com a chave SSH configurada no git).
- Respondidas no chat em 2026-12-07: P2 (ADR-0003 aceito) e P4 ("NADA de MOCK": a Release é o binário candle real; o operador repudia mock de binário). Em aberto: P1 (suposição) e P3 resolvida pelo PM: M3 parte do schema kp-finding.v1 do KP.
- Dev externo: opencode para tarefas `backend` desde a F0.3 (ordem do operador 2026-12-07); issues delas levam o rótulo dev-externo.
- Tarefas publicadas em 2026-12-07: F0.1 #31, F0.2 #32, M1.1-M1.3 #33-#35, M2.1-M2.5 #36-#40, M3.1-M3.3 #41-#43, M4.1 #44, F0.3 #46, F0.4 #48, F0.5 #49, M1.4 #50 (padrão candle; P5 respondida: mock só nos testes). P4 (binário só mock?) aberta, levantada pelo arquiteto no PR #47. A F0.2 (OSV vermelho por avisos novos no Cargo.lock) bloqueia todo PR. Formulário r1 (P1-P4): docs/perguntas-cliente-r1-2026-12-07.pdf, entregue em 2026-12-07.

**Why:** o repositório não estava no fluxo do time. As issues antigas foram abertas por auditores.
**How to apply:** na aprovação, publicar as tarefas (skill `publicar-tarefas`) ligando cada uma às issues existentes, sem duplicá-las.

O clone costuma estar sujo, com alterações do operador: commitar no `main` pelo índice temporário (`commit-tree`), sem trocar de branch.
