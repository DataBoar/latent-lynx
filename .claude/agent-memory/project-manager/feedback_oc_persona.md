---
name: feedback-oc-persona
description: No opencode, trocar para a persona do papel (backend-dev-senior) com shift+tab antes do /goal; nunca rodar no Build genérico
metadata:
  type: feedback
---
Antes de mandar o `/goal` ao opencode, trocar o agente primário para a persona do papel (`backend-dev-senior` nas tarefas `backend`) com `herdr pane send-keys <pane> shift+tab` e conferir no rodapé ("Backend-Dev-Senior ·") que a troca valeu.

**Why:** na F0.3 (2026-12-07) o PM rodou o opencode no `Build` genérico, sem as skills fixas da persona (`implementar-tarefa`, TDD), e o operador corrigiu.
**How to apply:** em toda missão nova do dev externo, logo depois do `agent start` e antes do `/goal`.
