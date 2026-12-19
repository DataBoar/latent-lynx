---
name: sbom-armadilhas
description: O que conferir num desenho ou PR de SBOM CycloneDX no latent-lynx (M2.x): normalização do PackageId, premissas do cargo-cyclonedx
metadata:
  type: feedback
---

Num PR que gere ou normalize SBOM com o `cargo-cyclonedx` (M2.2 a M2.5):
- **`PackageId` da raiz depende do nome da pasta:** a 0.5.10 grava `path+file:///<dir>#0.1.0` quando a pasta tem o nome do pacote e `#<nome>@0.1.0` quando não tem. Trocar só `file://<dir>` deixa o arquivo diferente entre clones. Reproduza com o mesmo crate em duas pastas de nomes diferentes e `diff` dos normalizados.
- **O cargo grava o caminho lógico** (não resolve symlink): o diretório a trocar sai do `bom-ref`/`workspace_root`, não do `realpath`.
- **Propriedades de target:** `--target all` gera `cdx:rustc:sbom:target:all_targets` em `metadata.properties`; o `...:triple` só sai com `--target <triple>`.
- **`cargo tree --format '{p}'`** traz `v` na versão e os sufixos `(*)` e `(proc-macro)`.
- **Aceitação "igual ao versionado"** (A2.2-2): com o dev e o QA numa pasta com o nome do pacote (o padrão do `git clone`), o teste não prova que a geração independe do nome da pasta. Peça o assert do `bom-ref` exato da raiz ou uma geração por um symlink de outro nome. Um script com os casos de duas tarefas precisa de seleção por tarefa, senão a aceitação da primeira sai com 1.
- Teste de atomicidade: confira se alguma falha acontece depois de a ferramenta escrever o arquivo lateral ao lado do `Cargo.toml`.

**Why:** foi o bloqueante do PR #63 (desenho M2.2). O teste de "duas pastas" do desenho usava pastas com o mesmo nome e passava.

**How to apply:** se o `cargo-cyclonedx` estiver instalado, execute as premissas num crate em `mktemp -d`; na raiz do repo, só com nome de saída único e `trap` que o apaga. Ver [[project-gates-cobertura]].
