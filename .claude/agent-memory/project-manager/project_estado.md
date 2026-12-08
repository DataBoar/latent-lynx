---
name: estado-do-projeto
description: Estado do latent-lynx — v0.1.0 publicada em 2026-12-08; o que está pendente depois da Release
metadata:
  type: project
---

**v0.1.0 PUBLICADA em 2026-12-08.** Tag assinada `v0.1.0` no merge `7faf8c8` (PR #54, épico único F0.3–F0.6 + M1.1/M1.2/M1.4 + LICENSE pública da maestro#121). Release: https://github.com/DataBoar/latent-lynx/releases/tag/v0.1.0 (tarball x86_64 com `candle` + SHA256SUMS; conferido: `sha256sum -c` OK numa pasta nova, `--version` = 0.1.0).

**Why:** objetivo único definido pelo operador era a Release (ver [[rumo-a-release]]).

**How to apply — pendente depois da Release (nada disso bloqueia):**
- Aceitação da M1.1 (`tests/aceitacao_m1_1.rs`, A1.1-2..9) registrada na #33, que segue aberta (`Refs #33`).
- Sugestões abertas das revisões do #54 (pareceres em `.claude/revisao-cega/pr54-*.md` e review 6244722268): `trap` no `package.sh`, D1.2-11c sempre pulado, escape do `notes.sh` no gawk (sug. 17), tar não reprodutível (M2.4), `paths-ignore: docs/**` × testes com `include_str!`, WARN do mock na lib e não no main (DM1.4-d sem ratificar).
- Cyber só cobriu o SHA 291e61f (`inconclusivo`, cobertura-incompleta); o bug do KP é o keen-platypus#533/PR #537, sem merge.
- keen-platypus: `kp_striker.go:926` chama o Lynx sem `--embedder` e quebra com a v0.1.0 (decidir issue lá quando o KP for usar a versão).
- Ratificar ADRs 0004, 0005 e 0007. Repo público: decisão e ação do operador.
- Plano: M2 em diante; P1 sem resposta (suposição: v0.1 não espera o kp-lynx-query).
- PRs que tocam `.claude/agent-memory` só o operador mescla (`merge-green` recusa o `--pm`).
