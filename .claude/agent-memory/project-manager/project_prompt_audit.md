---
name: prompt-audit-2026-12-18
description: Auditoria de prompts de 2026-12-18; o que ficou pendente e afeta o fluxo do PM
metadata:
  type: project
---

Em 2026-12-18 o operador aprovou o diff de um `/doctor prompt-audit`. Nada mudou no código do latent-lynx; as edições foram em `~/.claude` e `~/AGENTS.md`.

- projectAgents: commit `51415da` no branch local `chore/prompt-audit-fixes`, sem push nem PR. Até o merge, reinstalar os agentes desfaz as edições.
- Sem decisão do operador ainda: devs e QA chamam só o revisor-senior (o fluxo tem revisor-cego antes); "pergunta abre a rodada" x CLAUDE.md "só o que foi pedido"; um PR por issue x uma PR por fila ([[feedback_epic_pr]]).

**Why:** são conflitos entre instruções que carregam juntas; foram só sinalizados.
**How to apply:** não presumir resolvido; na primeira revisão de um PR, seguir as duas fases da skill `coordenar-fluxo`.
