---
name: rituais-pm
description: Rituais do PM no latent-lynx, da abertura ao fechamento, com as lições da M6 e da M5.3 (jan/2027)
metadata:
  type: feedback
---
As fontes vencem este resumo: `AGENTS.md`, `DOUTRINA.md`, `docs/plano.md` e o desenho da tarefa.

## Abrir
1. Ler `project_estado.md`, `git status -sb` e as PRs abertas. Arquivo solto que não é seu fica como está.
2. Ler a issue inteira, com todos os comentários paginados. Em PR, também reviews e achados inline.
3. Mudança de regra ou de arquitetura: desenho ou ADR em PR própria. O merge do operador vale como aprovação. Implementar só depois.

## Despachar
4. Um escritor por arquivo. O brief lista os arquivos permitidos, o que é proibido rodar e quem commita (a raiz).
5. Worker não commita, não escreve no GitHub e não cria outros agentes.
6. Revisor só lê, e tenta refutar. Achado sem reprodução é hipótese.
7. Relatório longo chega cortado: pedir formato compacto e conferir pelo diff.

## Medir sem viciar
8. Regra escrita e aprovada antes dos dados. Corpus conferido às cegas, commitado e com sha256 na issue antes de rodar modelo.
9. Com o baseline, olhar só os agregados. Ressalva vai para a issue antes de medir os candidatos.
10. Resultado estranho: recalcular por um caminho independente antes de publicar.
11. "Nenhum passou" é resultado. Não trocar a regra depois de ver os números.

## Publicar
12. Commit assinado, um assunto por commit, sem trailer de IA.
13. `./scripts/check-all.sh` inteiro com saída 0 no SHA exato, com os pesos dos três modelos, e `lint-here`. Commit novo, mesmo só de memória, pede gate de novo.
14. PR pronta, nunca draft, com `CHECK_ALL_EXIT=0`, resultado e limites. CI verde e `CLEAN` antes de chamar o operador.
15. Só o operador mescla, com `merge-green DataBoar/latent-lynx#<n>`.

## Fechar
16. Atualizar `project_estado.md` na PR aberta, nunca direto na `main`.
17. Chirp no vault, páginas duráveis e handoff no ai-memory (`default` / `databoar-latent-lynx`). O handoff é o último, com o SHA final.
18. Parar os workers e dizer o que não foi verificado.

**Comando do gate, na raiz do clone:**

```bash
M=$PWD/models
export LYNX_MODEL_DIR=$M/all-MiniLM-L6-v2
export LYNX_MODEL_DIR_ALT=$M/multilingual-e5-small
export LYNX_RETRIEVAL_MODEL_DIRS=$LYNX_MODEL_DIR:$M/paraphrase-multilingual-MiniLM-L12-v2:$LYNX_MODEL_DIR_ALT
./scripts/check-all.sh
```

**Why:** o operador pediu os rituais por escrito em 2027-01-02, antes de compactar a sessão.
**How to apply:** seguir na ordem. Ver [[feedback_epic_pr]], [[feedback_sempre_pr]] e [[feedback_revisao_tres_rodadas]].
