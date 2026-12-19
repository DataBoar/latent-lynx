---
name: fluxo-revisao
description: Particularidades do fluxo de revisão do latent-lynx (PR único, parecer cego sem as rodadas anteriores, cyber em SHA antigo)
metadata:
  type: project
---

**PR único por ordem do operador** (PR #54, 2026-12-07): memória dos agentes, pareceres cegos (`.claude/revisao-cega/`) e briefings entram no mesmo PR, o que contradiz o passo 9 da `revisar-pr`. Registre como "fora deste PR" para o PM decidir, sem bloquear.

**O revisor-cego não lê os pareceres anteriores**, nem os dele, então o "Em aberto" dele cobre só o SHA atual. Cabe ao senior ler os `pr<n>-<sha8>.md` anteriores no próprio PR (`git show <sha>:.claude/revisao-cega/...`) e reconferir no head as sugestões que continuam abertas.

**Cyber-senior:** o comentário é por SHA. Confira se ele é do head antes de tratar a segurança como coberta. No PR #54, só havia um `inconclusivo` de um SHA antigo. Um `nao-rodou` (`clone-com-trabalho`, `config-de-agente`) no head também é falta de cobertura: escreva-a no "Fora deste PR" para o PM.

**Why:** a lista completa de "Em aberto" é por onde o PM decide antes do merge.
**How to apply:** em toda primeira revisão de PR com pareceres cegos de SHAs anteriores.
