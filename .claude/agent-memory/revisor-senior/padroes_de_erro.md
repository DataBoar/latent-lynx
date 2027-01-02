---
name: padroes-de-erro
description: Tipos de erro já achados nas revisões do latent-lynx (scripts de release, testes de regressão, TDD em PR único, gates da feature candle)
metadata:
  type: project
---

**Testes de regressão:** o teste que "prova" a correção de um bloqueante anterior costuma parar numa pré-checagem e não chegar ao passo que diz exercitar (D1.2-10b no PR #54: binário ausente sai antes do `cp`). Siga o caminho do teste até a linha corrigida.

**Validação por formato:** os scripts de release recusam só um literal (`Unreleased`) em vez de exigir o formato do contrato (`AAAA-MM-DD`), e interpolam a versão em regex sem escapar os pontos (`grep`, `awk`). Teste com `TBD`, com o título vazio e com `0x1y0`. Escape passado por `awk -v` some no gawk (vira `.` com aviso), só o mawk o mantém: peça comparação literal (`index`).

**Retorno não conferido sem `set -e`:** os scripts usam `set -uo pipefail` sem `-e`, e uma `x=$(cmd | cut …)` que falha segue com `x` vazio, gravando o artefato e saindo com 0. Por exemplo, o `sha256sum` de um binário `chmod 0111` gerou um SBOM sem digest (PR #70). Em toda atribuição que alimenta um artefato, peça `|| fatal` e a validação do formato. Os testes do autor não pegam, porque todos os insumos deles podem ser lidos. O mesmo vale para opção com valor vazio (`--x ""`), que cai no modo padrão.

**TDD no PR único:** com vários commits de tarefas num PR só, confira a ordem teste→código de **cada** tarefa (`git log --format='%h %s' origin/main..<sha> -- <teste> <arquivo>`), não só das que a seção "Desvios" declara. A M1.1 teve a guarda depois do texto, sem declarar.

**Gate da feature `candle`:** o CI do PR faz `check`/`clippy` com `candle`, mas não `test`. Os braços `cfg(feature = "candle")` só rodam no `release.yml` (tag) ou no `check-all` com `LYNX_MODEL_DIR`. Rode-os você mesmo sem os pesos.

**Rodada de correção leva carona:** confira cada commit novo contra o desenho, não só os `fix:`. No PR #54, um commit da rodada datou o CHANGELOG e trocou o D1.1-3, antecipando o corte da M1.3 sem declarar.

**Aceitação sem pendente (sem vermelho):** a força do assert é a única prova. Procure `assert_ne!(code, Some(0))` onde o README dá exit exato, stdout vazio não conferido e a forma documentada trocada pela do teste (README indexa com `--input`, o teste usa stdin; PR #58). Cruze a tabela de cobertura do PR com as flags que cada teste realmente omite.

**Aceitação em script de várias tarefas** (`scripts/<área>/aceitacao.sh`): com PRs de dev separados, o exit agregado reprova a primeira tarefa por construção; peça seleção por tarefa. E confira se a aceitação pega o bloqueante do desenho que acabou de ser corrigido (PR #65: o `bom-ref` dependente do nome da pasta, B1 do #63, passava porque os clones têm o nome do pacote).

**Fechamento de issue:** `Closes` de tarefa cuja aceitação do QA não existe no PR (M1.1 sem `aceitacao_m1_1.rs`; M1.2 sem o `verify-release.sh`). Confira o evento `testes-prontos` na issue.

**Determinismo por troca de prefixo:** trocar `file://<dir>` por `file://.` não basta, porque o `PackageId` do cargo só leva o nome quando a pasta tem outro nome (`#0.1.0` contra `#nome@0.1.0`). Teste a fixture numa pasta com o nome do pacote e noutra com nome diferente (PR #63, SBOM). O `PackageId` é percent-encoded (`%20`) e o `workspace_root` não: guarda de "sobrou o caminho" que compara o texto cru não vê o codificado.

**Atomicidade sem teste:** o "falha em qualquer passo deixa o arquivo anterior" costuma ter testes só para falhas que acontecem antes de qualquer escrita. Peça uma ferramenta falsa que falha depois de escrever.

**Why:** levantados no PR #54 (2026-12-08), com risco alto na esteira de publicação.
**How to apply:** em todo PR que mexa em `scripts/release/`, `release.yml` ou em mais de uma tarefa num PR só.
