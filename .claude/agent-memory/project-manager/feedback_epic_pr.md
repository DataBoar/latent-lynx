---
name: feedback-epic-pr
description: UM PR aberto só, com vários commits separados por assunto; nunca um PR por issue nem por milestone
metadata:
  type: feedback
---
UM PR aberto só para o trabalho todo: vários commits, cada um com o seu assunto, num PR único. Todo trabalho novo (desenho, testes do QA, implementação) entra como commit no branch desse PR. Nunca um PR por issue, nem um por milestone.

**Why:** o operador (2026-12-07, em caixa alta): "EPIC SIGNIFICA JUNTAR MULTIPLOS COMMITS, SPLIT BY SUBJECT, FODA-SE OS ASSUNTOS, NUMA UNICA PR!!! E NAO UMA PR POR ISSUE". O PM tinha entendido "épico" como "um PR por milestone" e manteve o #54 (F0) e o #47 (desenhos M1) separados; cada PR reroda o CI inteiro e um branch não via a correção do outro.
**How to apply:** no latent-lynx, o PR único é o #54 (branch `tarefa/F0.3-candle-gate`). Todo agente (arquiteto, QA, opencode) commita nesse branch; o PM nunca abre PR novo sem ordem do operador. Revisão e merge acontecem quando o operador ou o fluxo fecharem um bloco.
