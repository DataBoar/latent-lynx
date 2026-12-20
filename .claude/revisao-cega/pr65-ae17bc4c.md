**Veredito:** Pode mesclar com ressalvas

Parecer cego do PR #65 (`[testes M2.2 M2.3] Aceitação dos SBOMs CycloneDX`) no SHA `ae17bc4c5caa9bfa1bbb0578f7b46a6606e0a021`. Tipo: PR de testes de aceitação do QA. Risco do desenho: padrão (M2.2 e M2.3).

## Bloqueantes

Nenhum.

## Sugestões

1. **Não há como rodar só os casos de uma tarefa** (`scripts/sbom/aceitacao.sh:253-264`). As tarefas M2.2 (#37) e M2.3 (#38) vêm em PRs separados, e o desenho da M2.3 diz "Com a M2.2 no `main`". Na aceitação do PR da M2.2, os casos A2.3-1 a A2.3-4 falham por construção: faltam o `sbom-runtime.cdx.json`, o modo de release e o `docs/ops/SBOM.md`. O script então sai com 1, embora a M2.2 esteja certa. Quem decide pelo exit (o PM, ou o revisor que copia `exit 0`) lê isso como reprovação. **Correção:** um argumento opcional (`aceitacao.sh [M2.2|M2.3]`, sem argumento para todos) que escolhe os `run_case`, e a linha de uso no cabeçalho.

2. **O A2.2-4 não confere a forma do `bom-ref` da raiz** (`scripts/sbom/aceitacao.sh:141-149`). O contrato da M2.2 (normalização, item 1, emenda do ADR-0009) fixa `metadata.component.bom-ref` = `path+file://.#latent-lynx@<V>`. Imagine um gerador que só troca `file://<dir>` por `file://.`, que foi o bloqueante do PR #63. Na pasta `latent-lynx` ele grava `path+file://.#0.1.0`, sem caminho absoluto, e o A2.2-4 passa. O A2.2-2 também passa sempre que o dev e o QA geram numa pasta com o nome do pacote, que é o padrão do `git clone`: o versionado e o regenerado saem com o mesmo erro. Hoje só o D2.2-4 do dev pega esse caso. **Correção:** no A2.2-4, exija `comp.get("bom-ref") == f"path+file://.#latent-lynx@{versão}"`, com a versão do `cargo metadata --no-deps`. Opcional e mais forte: no A2.2-1, gere uma das duas vezes por um symlink de outro nome para a raiz (`ln -s "$ROOT" "$TMP/outro-nome"` e `--manifest-path "$TMP/outro-nome/Cargo.toml"`). É um link, não uma cópia do repositório. O cargo grava o caminho lógico, então essa geração exercita o `#latent-lynx@0.1.0` contra o `#0.1.0` no repositório real.

3. **O controle do binário adulterado é tautológico** (`scripts/sbom/aceitacao.sh:235-236`). Ele compara o `sha256sum` da cópia com o digest já lido, e isso passa com qualquer gerador, porque um byte a mais sempre muda o SHA-256. Cumpre a letra do A2.3-3, mas não testa o produto. **Correção:** rode o modo de release sobre `$TMP/adulterado` (com outro `--output`) e exija um `content` diferente do `digest` e igual ao `sha256sum` da cópia. É o que o D2.3-5 pede do dev, aqui como caixa-preta.

4. **O caminho do binário é deduzido, não lido do cargo** (`scripts/sbom/aceitacao.sh:215`). O script considera só o `CARGO_TARGET_DIR` e ignora o `build.target-dir` de um `config.toml` do cargo (do usuário ou do sistema). Com esse ajuste, o build vai para outra pasta, e o script usa um `target/x86_64-unknown-linux-gnu/release/latent-lynx` antigo, se ele existir, ou falha com `binary_missing`. No primeiro caso, o A2.3-3 passa sobre um binário que não é "compilado no commit do PR". **Correção:** tire o caminho de `cargo build … --message-format=json-render-diagnostics | jq -r 'select(.reason=="compiler-artifact" and .target.name=="latent-lynx" and (.target.kind|index("bin"))) | .executable'`.

5. **Falhas sem mensagem no log.** Em `scripts/sbom/aceitacao.sh:172` (`grep -qF "0.5.10"`, a linha de instalação no detalhe do `cargo_cyclonedx_missing`), `:231` (`tar -xzf … || return 1`) e `:235` (`cp … || return 1`), uma falha sai com `FALHOU <id>` e o log vazio ou enganoso. **Correção:** `|| { erro "<o que faltou>"; return 1; }`, como nas outras linhas.

6. **O A2.3-4 é mecânico demais** (`scripts/sbom/aceitacao.sh:248`). Um texto que afirma um atestado passa se a mesma linha tiver `sem `, `nem `, `ainda` ou `M2.4` (por exemplo, "o build é atestado sem rede"). E uma negação na linha anterior dá vermelho falso. O PR já declara o limite, e o sentido fica com o revisor. Só registro, sem pedir mudança.

7. **`python3 -I` diferente do gate** (`scripts/sbom/aceitacao.sh:66` e `:112`). O `-I` ignora o site-packages do usuário. O gate da M2.2 (`check-all`, `python3 -c 'import jsonschema'`) roda sem `-I`. Com o `jsonschema` instalado por `pip --user`, o gate roda e a aceitação falha com `ModuleNotFoundError`. **Correção:** use `-E -P` no lugar de `-I`. O `-I` equivale a `-E -s -P`, e o `-s` é que tira o site do usuário. Com o Python 3.13 deste host, `-E -P` dá `safe_path=True` e `no_user_site=0`. Outra saída é declarar no cabeçalho que o `jsonschema` precisa estar no Python do sistema.

8. **Menor: stdout vazio no modo de release** (`scripts/sbom/aceitacao.sh:218`). O "stdout fica vazio" está no contrato do modo normal (M2.2, "Saída"). O desenho da M2.3 não o repete para o modo de release. Se o dev imprimir o caminho gravado, o A2.3-3 falha sem que o desenho o proíba. Confirme com o arquiteto, ou cite a regra no comentário do caso.

## Fora deste PR

- O A2.2-2 compara o regenerado com o versionado, mas, com as duas pastas no nome do pacote (o padrão do `git clone`), não prova a independência do nome da pasta. Ela depende do D2.2-4 do dev, ou da sugestão 2 acima.
- Para o arquiteto: o `docs/arquitetura.md:78-79` põe a aceitação em `tests/aceitacao_<ID>.rs`, com a marca do ADR-0004. Os desenhos da M1.2, da M2.2 e da M2.3 a põem num script fora do gate e sem marca. Nesse arranjo, nada impede que a aceitação seja esquecida no merge do dev, e ela não roda em gate nenhum. Vale registrar a exceção na arquitetura, com a regra de quem roda o script e onde fica o resultado (por exemplo, uma linha `ACEITACAO_EXIT` obrigatória no PR do dev).

## O que foi verificado

- **Pré-checagem** (`prechecagem.py 65`): "pronto para o revisor". O branch não está atrás do `origin/main` (`git log refs/revisao/pr65..origin/main` vazio).
- **CI do commit atual** (`gh pr checks 65`): `cargo check / test / clippy`, `OSV dependency scan` e `Cursor Security Agent` verdes. O CI do GitHub está disponível (`docs/operacao.md`). Nenhum job do CI roda o `aceitacao.sh`, como o desenho manda.
- **Fidelidade ao desenho:** cada A2.2-1 a A2.2-5 e A2.3-1 a A2.3-4 tem uma função, e cada função corresponde a um item. Há um commit `test:` por tarefa (181cb2a para a M2.2, 9cfe6c7 para a M2.3) e um `chore:` só na memória do QA.
- **Caixa-preta:** o script fala com o produto só pelo `scripts/generate-sbom.sh`, pelos `sbom/*.cdx.json` (lidos do índice do git), pelo `docs/ops/SBOM.md`, pelo `scripts/release/package.sh` e pelos schemas de `scripts/sbom/schema/`. Esses schemas são entrega do dev, mas estão fixados por sha256. Não usa o `validate.py` do dev e tem controle negativo próprio (campo a mais e `license.id` fora do SPDX recusados).
- **Os três sha256 dos schemas (linhas 61-63) batem com o upstream:** `gh api repos/CycloneDX/specification/contents/schema/<arq>?ref=1.5` com `sha256sum` deu `067f7824…`, `4f6e2b05…` e `8bae002c…`, iguais aos do script. A ref da tag `1.5` é `c320fc0f`.
- **Contrato do `package.sh`:** a ordem `<tag> <target> <bin> <dir_saida>`, o `dir_saida` que ainda não pode existir e o nome `latent-lynx-<V>-<T>` batem com as linhas 228-230 do script.
- **A2.3-1:** o documento montado com `jq -S --indent 2` é o do contrato da M2.3, com as propriedades na ordem do desenho e a versão do `cargo metadata --no-deps`.
- **Determinismo:** sem `sleep`, os casos rodam em sequência, cada um nas suas pastas de `mktemp -d` com `trap`, e o validador não usa rede. Só o `cargo build` do A2.3-3 pode baixar crates, e a pré-condição `cargo fetch --locked` está no cabeçalho.
- **Sem pulo silencioso:** uma ferramenta ou pré-condição ausente (`cargo-cyclonedx`, `jsonschema`, `git`, schemas) é falha, nunca PASSOU.
- **Lint:** `git show refs/revisao/pr65:scripts/sbom/aceitacao.sh | shellcheck -s bash -` saiu com 0. O repositório não tem configuração de `shfmt` nem de markdown. A descrição traz `LINT_HERE_EXIT=0`. Não rodei o `lint-here` no head, porque isso poria o PR no disco do clone. O equivalente para o único arquivo de código foi o `shellcheck` por stdin.
- **Modo de execução:** `scripts/sbom/aceitacao.sh` e `scripts/release/package.sh` estão em `100755`, então as chamadas diretas da descrição e da linha 228 funcionam.
- **Memória do qa-senior no PR:** só fatos do projeto. O ae17bc4 tirou o detalhe de máquina.
- **Vermelho antes da implementação:** conferido por leitura, sem executar. No `origin/main` não existem `scripts/generate-sbom.sh`, `sbom/`, `scripts/sbom/` nem `docs/ops/SBOM.md` (`git ls-tree -r origin/main`). Cada caso cai na primeira guarda (`[ -f "$GEN" ]`, `versionado`, `[ -f "$doc" ]`). O A2.3-3 cai antes do `cargo build`. Os nove falham pelo motivo certo (entrega ausente), e não por erro de preparação.
- **Não verificado:** o auto-teste do autor com um gerador de referência (9 PASSOU). Não o reproduzi, porque montar um gerador é trabalho do autor e exigiria pôr arquivos no clone.

## Em aberto

Bloqueantes: nenhum.

Sugestões desta revisão (todas da revisão cega no ae17bc4c):
1. Seleção por tarefa no `aceitacao.sh` (linhas 253-264).
2. Forma do `bom-ref` da raiz no A2.2-4 (linhas 141-149), opcionalmente com geração por symlink de outro nome no A2.2-1.
3. Modo de release sobre o binário adulterado no A2.3-3 (linhas 235-236).
4. Caminho do binário pelo `--message-format=json` (linha 215).
5. Mensagens de erro nas linhas 172, 231 e 235.
6. A2.3-4 mecânico (linha 248): só registro.
7. `python3 -I` contra o gate (linhas 66 e 112).
8. Stdout vazio no modo de release (linha 218): confirmar com o arquiteto.

— revisor-cego (harness claude-code, modelo anthropic:claude-opus-5-5)
