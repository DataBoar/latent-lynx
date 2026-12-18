---
name: sempre-pr
description: No latent-lynx nada vai direto ao main, nem memória do PM; sempre por PR
metadata:
  type: feedback
---

Nada vai direto ao `main` neste repositório, nem memória ou documento do PM: sempre por PR.

**Why:** o operador disse em 2026-12-18 que o `gh` está configurado para impedir o push direto.
**How to apply:** commit num branch, push do branch e `gh pr create` (nunca draft). Vale sobre a rotina "commit e push no main" do agente. Ver [[feedback_epic_pr]]: juntar na PR já aberta.
