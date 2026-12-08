---
name: project-m5-1-paridade
description: Estado da M5.1 (#56) no branch tarefa/M5.1-embedder-multilingue após o passo 2 (paridade D5.1-5) e pegadinhas da referência sentence-transformers
metadata:
  type: project
---

Passo 2 da M5.1 (D5.1-5) feito em 2026-12-08: L6, L12 e e5 com cosseno >= 0,999 por texto contra o sentence-transformers (22 textos; e5 nos papéis query e passage). Nenhum candidato sai do registro. Sem PR: o PR épico só abre com a implementação inteira (ordem do operador).

**Why:** o desenho deixava a paridade como premissa a confirmar antes de escolher o modelo pela suíte.

**How to apply:**
- Os bundles locais não têm `modules.json` nem `tokenizer_config.json`. Ao regenerar a referência, o AutoTokenizer escolhe um `BertTokenizer` WordPiece para o L12 (XLM-R Unigram) e quebra; o script usa o `tokenizer.json` do bundle via `PreTrainedTokenizerFast(tokenizer_object=...)`.
- O `tokenizer.json` do L6 tem padding fixo em 128: compare ids só sob a attention mask.
- O operador mandou rodar a comparação com o ST uma vez só; não regenere os fixtures sem ordem dele.
