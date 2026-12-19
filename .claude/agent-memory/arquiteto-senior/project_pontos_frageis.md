---
name: pontos-frageis-latent-lynx
description: Pontos frágeis do latent-lynx notados no desenho da M1 (2026-12-07) — clone sujo, base de arquitetura ausente, release
metadata:
  type: project
---

- O clone canônico pode ficar num branch antigo com `README.md` modificado pelo operador; o `git switch` para o `origin/main` é recusado. Entreguei docs sem tocar a árvore: índice temporário (`GIT_INDEX_FILE` em mktemp) + `read-tree origin/main` + `hash-object -w` + `commit-tree -S` + push do SHA para um branch novo + PR.
  **Why:** o `main` exige PR e commit assinado; stash/commit do trabalho do operador é proibido.
  **How to apply:** antes de mexer, `git status`; se sujo, use o caminho por plumbing. Outros agentes trocam o branch do clone durante a sessão (em 2026-12-07 o PM moveu a edição do operador para `wip/operador-readme-agents`): não conclua nada pelo `git status` do início.
- `docs/arquitetura.md` e `docs/decisoes.md` entraram pelo épico F0 (PR #54, que incorporou o #51); as decisões ficam em `docs/adr/ADR-NNNN-*.md` e o índice em `docs/decisoes.md`.
- Rust: não há `xfail(strict)`; teste de aceitação pendente precisa de convenção própria (a definir na base).
- O operador vetou o `mock` no artefato publicado (P4, 2026-12-07: "NADA de MOCK"): a Release sai com `--features candle`. Eu tinha suposto o build padrão, seguindo o ADR-0003, e o desenho da M1.2 precisou ser revisado.
  **Why:** o operador quer que o produto entregue faça de verdade o que promete, e não um esqueleto de teste.
  **How to apply:** em artefato publicado, nunca suponha o caminho do `mock`; na dúvida, suponha o caminho real e pergunte.
- `ci.yml`/`osv-scanner.yml` rodam em push no `main` sem `paths-ignore` de docs (gasto de cota).
- M2.2 (PR #63, 2026-12-19): premissa de ferramenta lida só do fonte deixou passar um defeito. A normalização "troca `file://<dir>` por `file://.`" dependia do nome da pasta do clone (o `PackageId` da raiz é `#<versão>` ou `#<nome>@<versão>`), e o teste D2.2-4 usava duas pastas com a mesma forma de nome. O revisor-cego achou; virou emenda datada no ADR-0009, já aceito.
  **Why:** ADR aceito não se reescreve, e cada emenda pesa para o operador; testar a premissa antes de gravar sai mais barato.
  **How to apply:** premissa de ferramenta se executa antes de gravar (o D2.2-1 do dev é a reconfirmação, não o primeiro teste). Teste de "independe do lugar" varia o nome da pasta, inclusive um igual ao do pacote, e um symlink.
