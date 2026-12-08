---
name: pontos-frageis-latent-lynx
description: Pontos frágeis do latent-lynx notados no desenho da M1 (2026-12-07) — clone sujo, base de arquitetura ausente, release
metadata:
  type: project
---

- O clone canônico pode ficar num branch antigo com `README.md` modificado pelo operador; o `git switch` para o `origin/main` é recusado. Entreguei docs sem tocar a árvore: índice temporário (`GIT_INDEX_FILE` em mktemp) + `read-tree origin/main` + `hash-object -w` + `commit-tree -S` + push do SHA para um branch novo + PR.
  **Why:** o `main` exige PR e commit assinado; stash/commit do trabalho do operador é proibido.
  **How to apply:** antes de mexer, `git status`; se sujo, use o caminho por plumbing. Outros agentes trocam o branch do clone durante a sessão (em 2026-12-07 o PM moveu a edição do operador para `wip/operador-readme-agents`): não conclua nada pelo `git status` do início.
- Não há `docs/arquitetura.md` nem `docs/decisoes.md` (2026-12-07); as decisões ficam em `docs/adr/ADR-NNNN-*.md`. Decisões dos desenhos M1.x ficaram como "propostas" no próprio desenho até a base existir.
- Rust: não há `xfail(strict)`; teste de aceitação pendente precisa de convenção própria (a definir na base).
- O operador vetou o `mock` no artefato publicado (P4, 2026-12-07: "NADA de MOCK"): a Release sai com `--features candle`. Eu tinha suposto o build padrão, seguindo o ADR-0003, e o desenho da M1.2 precisou ser revisado.
  **Why:** o operador quer que o produto entregue faça de verdade o que promete, e não um esqueleto de teste.
  **How to apply:** em artefato publicado, nunca suponha o caminho do `mock`; na dúvida, suponha o caminho real e pergunte.
- `ci.yml`/`osv-scanner.yml` rodam em push no `main` sem `paths-ignore` de docs (gasto de cota).
