---
name: feedback-rumo-release
description: Regras do operador até a v0.1.0 do latent-lynx: objetivo único a Release, código antes de papel, revisão uma vez, relato em 3 linhas
metadata:
  type: feedback
---
Ordem do operador (2026-12-07), até a tag v0.1.0 e a GitHub Release:
1. Objetivo único: a Release. ADR novo, arquitetura e M2+ esperam.
2. Código antes de papel: chega de docs até a Release.
3. Teste de aceitação só onde muda comportamento (M1.4). M1.1 sem QA; M1.2 se prova com dry-run.
4. No máximo 2 agentes; subagente com mais de ~15 min ou ~100 mil tokens sem commit: parar e rever o pedido.
5. Revisão (cego, confronto e cyber) uma vez só, no SHA final do #54; commit só de docs não vai ao cego.
6. Higiene no mesmo PR: só `models/` (pesos) e `.source-aware/` (scanner) no .gitignore. Os PDFs do cliente e a `.claude/agent-memory` FICAM no repo (correção de 2026-12-07).
7. Ao operador: SHA, o que passou e o que falta, em até 3 linhas. Sem tabela de plano.
8. Depois do merge e da tag, parar e avisar.

**Why:** paciência esgotada do operador com rodadas longas de papel e revisão sem entrega.
**How to apply:** em toda decisão de despacho até a Release.
