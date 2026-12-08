---
name: aceitacao-readme-folgas
description: Onde a aceitação caixa-preta do latent-lynx costuma declarar mais cobertura do que tem (README × asserts, padrões, stale_index)
metadata:
  type: feedback
---

Num PR de aceitação que "confirma o README" (M1.1, PR #58), confronte cada linha da tabela de saídas do README com um assert:
- **exit mais frouxo que o README:** `assert_ne!(code, Some(0))` onde o README diz exit 1;
- **padrão declarado como coberto, mas o teste passa a flag explícita** (`--top-k`, `--max-record-bytes`);
- **"stdout vazio" do modo index** sem assert;
- **"coberto pela unidade"** que só cobre um ramo: o `stale_index_rejects_embedder_mismatch` não cobre o `--allow-stale-index` nem o `weights_sha256_mismatch`. O `stale_index` é inalcançável pela CLI sem `candle`, porque o `make_embedder` roda antes do `check_index_fresh`.

**Why:** o QA e o desenho herdam a mesma tabela de cobertura do inventário. A folga não aparece no CI verde.

**How to apply:** abra o README na tabela de saídas e mapeie linha → teste antes de aceitar a tabela de cobertura do PR. Com o clone noutro branch e sujo, valide o fmt por stdin (`git show <sha>:<arq> | rustfmt --check --edition 2021`) e leia o clippy no CI.
