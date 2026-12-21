# SBOM CycloneDX (docs/ops/SBOM.md)

## Os dois arquivos

O diretório `sbom/` contém dois arquivos JSON CycloneDX 1.5:

- **`sbom-application.cdx.json`** — dependências do projeto, gerado pelo `cargo-cyclonedx 0.5.10` (passos 2-5 de `scripts/generate-sbom.sh`).
- **`sbom-runtime.cdx.json`** — identidade do executável `latent-lynx`, gerado pelo script (sem cargo-cyclonedx), com o target `x86_64-unknown-linux-gnu` e a feature `candle`.

Ambos são regenerados com `scripts/generate-sbom.sh` (sem opções para gerar os dois).

## Adaptação sem contêiner

O projeto não tem imagem Docker, então não há Syft nem SBOM de imagem (ADR-0003). O SBOM do binário descreve o executável pela identidade, pelo target e pela feature — o executável é o artefato empacotado na Release. Os crates estão no SBOM das dependências.

## Por que o arquivo versionado não tem digest

O hash SHA-256 do executável muda a cada build (o `target/` não vai para o repositório). O arquivo `sbom-runtime.cdx.json` versionado não tem digest.

### Como conferir o digest de um binário baixado

```bash
sha256sum latent-lynx
# O hash deve ser igual a `hashes[0].content` do SBOM de release
```

## Gerar o SBOM do binário com digest (modo de release)

```bash
scripts/generate-sbom.sh --release-binary <binário> --output <arquivo>
```

Escreve só o `<arquivo>`: o mesmo documento do `sbom-runtime.cdx.json`, mais `metadata.component.hashes` com o SHA-256 do executável (não do `.tar.gz`). Não toca o `sbom/` e não precisa do `cargo-cyclonedx`. Recusa sobrescrever um arquivo existente.

## O que não está em nenhum dos dois

Os pesos do modelo (`.safetensors`) não aparecem em nenhum SBOM (ADR-0003, ADR-0006: a Release não os leva).

## O que ainda não existe

- O gate de desatualização dos SBOMs (M2.5).
- A procedência e a publicação do SBOM na Release (M2.4).

## Referências

- ADR-0003 e ADR-0010: o SBOM do binário descreve o artefato.
- ADR-0006: os pesos não são incluídos.