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
- M2.2/M2.3 (2026-12-18): as premissas do `cargo-cyclonedx` 0.5.10 (bom-ref da raiz com caminho absoluto, `SOURCE_DATE_EPOCH` tira o `serialNumber`, sem flag some o `candle`, arquivo escrito ao lado do `Cargo.toml`) foram lidas do código-fonte, não executadas: a ferramenta não estava no host e não instalei (o `cargo install` compila em `/tmp`, que é RAM).
  **Why:** a regra manda testar premissa; o D2.2-1 é o teste, primeiro passo do dev.
  **How to apply:** se o dev relatar falha no D2.2-1, a normalização do ADR-0009 é o que muda; revise o desenho antes do `feat:`.
