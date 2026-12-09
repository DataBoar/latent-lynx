---
name: revisao-tres-rodadas
description: Lições da revisão do PR #54 — loop do opencode, teste que não prova, consenso de revisores, CHANGELOG datado
metadata:
  type: feedback
---

1. **Consenso de revisores = corrigir.** Quando cego, revisor-senior e adversarial concordam e ninguém refuta, corrija sem discutir (operador, 2026-12-08).
   **Why:** três rodadas de "corrigir" no #54 vieram de defeitos reais (SHA256SUMS absoluto, cp sem -e, tag sem data).
   **How to apply:** compare os pareceres; o que dois ou mais sustentam entra na correção.
2. **Teste que conserta tem de falhar sem o conserto:** prove por mutação (tirar o `-e` e ver o teste ficar vermelho). Dois testes "de cp" passaram sem provar nada.
3. **opencode entra em loop em experimento no shell** (3× o mesmo `check_pinning`): na 2ª repetição, `esc` e ordem direta "edite o arquivo X e rode Y". Correção pequena e já apontada: o PM faz direto, mais rápido.
4. **Tag final exige CHANGELOG datado** (`check-tag.sh`): data na seção no mesmo PR da Release, declarada em "Desvios do processo" com quem autorizou — senão o revisor bloqueia (B5).
5. **Nunca `git checkout -- <arquivo>` para desfazer mutação** em arquivo que já tem correção sua não commitada; desfaça com o mesmo `sed` (o gate barrou a tempo).
6. **Conferência que não relê o corpo:** sem commit novo, o revisor repete o veredito; mudança só no corpo do PR → leve a decisão ao operador em vez de chamar uma 3ª vez.
