# Release CI (M1.2)

Este documento descreve o pipeline de publicação da `latent-lynx`, disparado por tags `v*`.

## Gatilho

- **Apenas** `push` de tags `v*` (`vX.Y.Z` ou `vX.Y.Z-rc.N`).
- Nenhum `pull_request`, `push` em branch nem `workflow_dispatch`.

## Tags aceitas

| Formato | Tipo |
|---------|------|
| `vX.Y.Z` | Versão final |
| `vX.Y.Z-rc.N` | Pré-versão de teste |

- `X`, `Y`, `Z`, `N`: inteiros sem zero à esquerda (exceto o próprio `0`).
- Qualquer outra tag falha antes do build.

## Validações (ordem)

1. Formato da tag (`vX.Y.Z` ou `vX.Y.Z-rc.N`).
2. Versão da tag igual ao `package.version` do `Cargo.toml`.
3. Commit da tag alcançável a partir de `origin/main` (`git merge-base --is-ancestor`).
4. (Só tag final) `CHANGELOG.md` tem seção `## [X.Y.Z] - AAAA-MM-DD` (não `Unreleased`).

## Build e verificação

- Runner: `ubuntu-24.04` fixo.
- Toolchain Rust: `1.100.1` fixa.
- Testes: `cargo test --release --locked --features candle --target x86_64-unknown-linux-gnu` (sem `LYNX_MODEL_DIR`; testes de pesos saem cedo e contam como passados).
- Build: `cargo build --release --locked --features candle --target x86_64-unknown-linux-gnu`.
- Verificação rápida do binário (smoke):
  - `--version` imprime `latent-lynx X.Y.Z`.
  - `--embedder candle` sem `--model-dir` falha com `requires --model-dir`.
  - `--embedder candle --model-dir <dir vazio>` falha sem criar arquivo no dir.
  - Sem `--embedder` (padrão `candle`) falha com `requires --model-dir`.

## Artefatos

`V` = tag sem o `v` (inclui `-rc.N` se houver). `T` = `x86_64-unknown-linux-gnu`.

| Arquivo | Conteúdo |
|---------|----------|
| `latent-lynx-V-T.tar.gz` | Diretório `latent-lynx-V-T/` com: `latent-lynx` (0755, feature `candle`), `LICENSE`, `README.md`, `CHANGELOG.md`, `models/README.md` |
| `SHA256SUMS` | Uma linha por pacote: `<64 hex>␠␠<nome>` |

**A Release contém exatamente esses 2 arquivos.**

## Publicação

- `gh release create "$TAG" --verify-tag --title "$TAG" --notes-file <notas> dist/*`
- Tag final: notas = corpo da seção `## [X.Y.Z] - …` do CHANGELOG (sem título, até próximo `## [`).
- Tag `-rc.N`: `--prerelease --latest=false`, notas fixas "Pré-versão de teste do release CI. Não usar em produção."
- Release existente para a tag: falha sem tocar nela (sem `--clobber`). Para republicar: apague a Release (não a tag) e rode o job de novo.

## Segurança do workflow

- `permissions: {}` no topo; job tem `contents: write`.
- `GH_TOKEN` só no `env` do passo "Create GitHub Release". Build/test não recebem o token.
- `actions/checkout@df4cb1c069e1874edd31b4311f1884172cec0e10` (v6.0.3), `persist-credentials: false`. Única Action.
- Contextos (`github.ref_name`) entram nos `run:` só por `env:`, nunca interpolados com `${{ }}`.
- Sem cache. `concurrency: release-${{ github.ref }}`, `cancel-in-progress: false`.

## Verificação local (`sha256sum -c SHA256SUMS`)

```bash
# Baixe a Release (ex.: v0.1.0-rc.1)
gh release download v0.1.0-rc.1 -D /tmp/lynx-rel
cd /tmp/lynx-rel
sha256sum -c SHA256SUMS
# Se ok, extraia e teste:
tar -xzf latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz
./latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu/latent-lynx --version
```

## Recuperação de publicação parcial

Se o upload cair no meio, a Release fica incompleta e uma nova execução falha (Release já existe). Recuperação: **apague a Release (não a tag)** no GitHub e rode o job de novo.

## Limite de glibc

O binário é gerado no `ubuntu-24.04` (glibc 2.39) e pode não rodar em distros com glibc mais antiga. Não foi testado em glibc < 2.39. Um binário musl estático fica para depois, se alguém pedir.

## Scripts locais (fonte da verdade)

| Script | Função |
|--------|--------|
| `scripts/release/check-tag.sh` | Valida tag, versão, ancestralidade, CHANGELOG |
| `scripts/release/notes.sh` | Gera notas da Release |
| `scripts/release/smoke.sh` | Verificação rápida do binário |
| `scripts/release/package.sh` | Empacota + SHA256SUMS (staging em `mktemp -d` com `trap`) |
| `scripts/release/test.sh` | Testes unitários dos scripts acima (roda no `check-all.sh`) |

Rodam só com `bash`, `coreutils`, `tar`, `jq` e `cargo` (nada instalado no runner além da toolchain).

## SBOM

Os SBOMs do projeto e o que cada um descrevem estão em `docs/ops/SBOM.md`.
