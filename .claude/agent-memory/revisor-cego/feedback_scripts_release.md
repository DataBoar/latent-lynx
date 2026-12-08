---
name: scripts-release-armadilhas
description: Erros já vistos nos scripts de release em bash do latent-lynx (checksum, set -e, contrato do desenho) e como reproduzi-los
metadata:
  type: feedback
---

Nos scripts de release (`scripts/release/*.sh`, M1.2), procure:
- **`sha256sum` com caminho:** o `sha256sum "$DIR/arq"` grava o caminho no `SHA256SUMS`, e o `-c` do cliente falha. O teste do autor rodava o `-c` com o arquivo ainda no lugar original e passava. Reproduza copiando só os arquivos publicados para outra pasta.
- **`set -uo pipefail` sem `-e`:** um `cp` ou um `tar` que falhe ainda sai com 0. Confira o retorno de cada passo que gera artefato. Um conserto desses só vale com teste que o mate: tire o `-e` no clone, rode o `test.sh` e restaure com `git checkout --`. O "teste do `cp` falho" do autor parava na pré-checagem do binário, antes do `cp`.
- **Pulo silencioso no `test.sh`** (D1.2-11c em `target/release`, que nenhum gate gera): leia as linhas `PULADO` da saída antes de aceitar o total de "passaram".
- **Contrato do desenho invertido num commit `fix:` posterior**, com a justificativa só na mensagem do commit. Compare o teste com a tabela de scripts do `docs/desenho/M1.2.md`.
- **Validação só de literal** (por exemplo, recusar `Unreleased` em vez de exigir `AAAA-MM-DD`): teste um texto qualquer.

**Why:** foram os bloqueantes do PR #54. Os testes do autor tinham o mesmo ponto cego do código.

**How to apply:** se o clone estiver limpo e no SHA revisado, rode o script do PR direto dele, com a saída num diretório temporário com `trap`. Um script lido por `bash <(git show …)` muda o `REPO_ROOT` e produz falhas que não existem.
