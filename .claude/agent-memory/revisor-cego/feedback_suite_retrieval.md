---
name: suite-retrieval-armadilhas
description: O que conferir num PR com suíte de retrieval, registro de modelos ou embed_query no latent-lynx (M5.x)
metadata:
  type: feedback
---

Num PR que mexa na suíte de retrieval (`tests/fixtures/retrieval`), no registro de modelos ou no papel do texto (`embed`/`embed_query`):
- **Fiação na CLI:** confira se `run_query` em `src/main.rs` chama `embed_query`. A suíte mede pela biblioteca, e o `MockEmbedder` devolve o mesmo vetor nos dois métodos, então nenhum teste sem pesos pega o `--query` com o prefixo errado.
- **Consultas "da issue" que não são da issue:** compare o texto das consultas `origem: "issue-56"` com a tabela da issue. Os números da regra de escolha e a decisão do operador saem delas.
- **Regras do corpus que o desenho manda conferir na revisão:** meça a regra de paráfrase por script (palavras com 5 ou mais letras da consulta contra o alvo) e procure hostname, usuário e postura de segurança do operador, porque o repo é público.
- **TDD por incremento:** confira se cada passo do desenho tem o seu `test:`. Teste e código no mesmo `feat:`, e métricas já prontas no `test:`, já apareceram.

**Why:** foram os bloqueantes do PR #61 (M5.1). O autor documentou o prefixo no README e no CHANGELOG sem ligá-lo no binário, e a regra de escolha rodou sobre consultas inventadas.

**How to apply:** comece pelo diff do `main.rs` e por um `grep` dos textos da issue em `queries.jsonl`, antes de ler os testes. Ver [[project-gates-cobertura]].
