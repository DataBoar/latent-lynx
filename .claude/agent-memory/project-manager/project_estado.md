---
name: project-estado-lynx
description: Estado do latent-lynx: v0.1.0 publicada; M5.1 (#56) priorizada antes da M2, no PR épico #61, parada em B1–B4 e nas perguntas Pe/Pf
metadata:
  type: project
---
Plano aprovado em 2026-12-07 (PDF `docs/visao-projeto-2026-12-07.pdf`); o "cliente" é o próprio operador (Fabio). Release v0.1.0 publicada em 2026-12-08.

Estado em 2026-12-08 (fim da rodada 1, US$ 41,07):
- Ordem do operador: M5.1 (#56, embedder multilíngue pt-BR) antes da M2 (#37–#40). PR épico único **#61** (branch `tarefa/M5.1-embedder-multilingue`), com a memória dentro (ex-PR #57 fechado).
- PR #61: gate verde em fb8c466 (CHECK_ALL_EXIT=0, LINT_HERE_EXIT=0). Parecer cego de fb8c466 = corrigir: B1 `--query` usa `embed` (src/main.rs:145); B2 consultas "issue-56" não são as da #56; B3 corpus com dados do T14 e paráfrase não cumprida; B4 TDD fora de ordem sem seção de desvios. Parecer em `.claude/revisao-cega/pr61-fb8c4661.md`.
- **Próximos passos:** (1) resposta do operador a Pe (suíte v2, recomendada, ou aceite da v1) e Pf (dados do T14); (2) correção B1/B4 pelo dev; (3) cyber-senior barrada pela trava config-de-agente por causa de `.claude/revisao-cega/pr58-79e16918.md` no épico: operador escolhe rodar o cano à mão, tirar o parecer do épico ou seguir sem cyber; (4) depois, revisor-cego no SHA novo e revisor-senior (confronto).
- Respostas no chat (2026-12-08): Pa sim restringida pela Pc (só texto público ou sintético); paridade obrigatória (feita: cosseno 1,0 nos 3 modelos, sentence-transformers 6.3.0); `.gitleaksignore` com 3 sha256 de tokenizer autorizado; Pd opção 1 (padrão L6, README recomenda e5) — a rever com Pe.
- Tarefas novas: [M1.5] #59 (sugestões do #58 + readme_scope frágil), [M5.2] #60 (q021; premissa afetada pela B2).
- `merge-green --pm` recusa: operacao.md sem o modo, PR tocando `.claude/agent-memory/`, sem cyber. Quem mescla é o operador (`merge-green DataBoar/latent-lynx#<n>`).
- Dev externo opencode (TUI no herdr, persona backend-dev-senior via shift+tab x5, /goal + Tab): Auto caiu em nemotron-3-ultra; quebrou regras (/tmp, caminhos /home fixos, asserções, README) — brief com regras duras e conferência por script obrigatórias; conferir o TEXTO dos fixtures, não só contagens.
- `main` protegido exige PR: o PM commita plano/memória no branch épico (commit-tree quando o clone está em uso).

**Why:** retomar a rodada sem reler o histórico. **How to apply:** ler isto, o PR #61 e a #56 antes de despachar.
