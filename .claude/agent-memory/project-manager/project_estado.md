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
- Perguntas P1 a P3 em aberto (estão no plano), sem formulário: o operador responde no chat.

**Why:** o repositório não estava no fluxo do time. As issues antigas foram abertas por auditores.
**How to apply:** na aprovação, publicar as tarefas (skill `publicar-tarefas`) ligando cada uma às issues existentes, sem duplicá-las.

O clone costuma estar sujo, com alterações do operador: commitar no `main` pelo índice temporário (`commit-tree`), sem trocar de branch.
