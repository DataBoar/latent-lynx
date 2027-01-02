# SBOM CycloneDX (docs/ops/SBOM.md)

## Os dois arquivos

O diretório `sbom/` contém dois arquivos JSON CycloneDX 1.5:

- **`sbom-application.cdx.json`** — dependências do projeto, gerado pelo `cargo-cyclonedx 0.5.10` (passos 3 a 7 de `scripts/generate-sbom.sh`).
- **`sbom-runtime.cdx.json`** — identidade do executável `latent-lynx`, gerado pelo script (sem cargo-cyclonedx), com o target `x86_64-unknown-linux-gnu` e a feature `candle`.

Ambos são regenerados com `scripts/generate-sbom.sh` (sem opções para gerar os dois).

O gerador recusa, com exit 1 e sem mudar os arquivos do `--out-dir`:

- `argumento_invalido`: `--out-dir` vazio, ou `--manifest-path` com `../` através de um symlink (use o caminho sem `..`);
- `normalize_failed`: o caminho local do projeto sobrou no resultado, literal ou percent-encoded (`/a b` como `/a%20b`).

## Gate de desatualização

```bash
scripts/check-sbom.sh
```

Regenera os dois numa pasta temporária e compara byte a byte com os do `sbom/`, sem escrever ali. O `scripts/check-all.sh` o roda na etapa `sbom atualizado`. Quem muda o `Cargo.lock` ou a versão regenera os arquivos e os inclui no mesmo commit: o gate lê os arquivos do disco, não os do commit.

Sai com 0 e sem saída quando os dois estão em dia. Sai com 1 e `check-sbom: fatal: <código>: <detalhe>` nestes casos:

| Código | Causa |
|--------|-------|
| `sbom_missing` | Um dos dois arquivos não existe |
| `sbom_invalid` | O arquivo não é JSON ou o `bomFormat` não é `CycloneDX` |
| `sbom_stale` | O arquivo difere do regenerado (dependência, versão ou edição à mão) |
| `regenerate_failed` | O gerador falhou; a linha dele vem no detalhe |
| `jq_missing`, `bad_args` | Falta o `jq`, ou opção errada |

O gate não confere o hash de um binário local: o arquivo versionado não tem digest (ADR-0010), então não há com o que comparar.

## Adaptação sem contêiner

O projeto não tem imagem Docker, então não há Syft nem SBOM de imagem (ADR-0003). O SBOM do binário descreve o executável pela identidade, pelo target e pela feature — o executável é o artefato empacotado na Release. Os crates estão no SBOM das dependências.

## Por que o arquivo versionado não tem digest

O hash SHA-256 do executável muda a cada build (o `target/` não vai para o repositório). O arquivo `sbom-runtime.cdx.json` versionado não tem digest.

### Como conferir o digest de um binário baixado

```bash
sha256sum latent-lynx
# O hash deve ser igual a `metadata.component.hashes[0].content` do SBOM de release
```

## Gerar o SBOM do binário com digest (modo de release)

```bash
scripts/generate-sbom.sh --release-binary <binário> --output <arquivo>
```

Escreve só o `<arquivo>`: o mesmo documento do `sbom-runtime.cdx.json`, mais `metadata.component.hashes` com o SHA-256 do executável (não do `.tar.gz`). Não toca o `sbom/` e não precisa do `cargo-cyclonedx`. Recusa sobrescrever um arquivo existente. Se não consegue calcular o SHA-256, sai com 1 e não escreve nada: não existe SBOM de release sem digest.

## O que não está em nenhum dos dois

Os pesos do modelo (`.safetensors`) não aparecem em nenhum SBOM (ADR-0003, ADR-0006: a Release não os leva).

## O que ainda não existe

- A procedência e a publicação do SBOM na Release (M2.4).

## Referências

- ADR-0003 e ADR-0010: o SBOM do binário descreve o artefato.
- ADR-0006: os pesos não são incluídos.