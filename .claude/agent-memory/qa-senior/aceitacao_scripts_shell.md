---
name: aceitacao-scripts-shell
description: Aceitação em script shell (M1.2, M2.2/M2.3 SBOM) fora do check-all, e como fazer o auto-teste dela antes da implementação
metadata:
  type: project
---

Quando a tarefa é script (não código Rust), o desenho pede `scripts/<área>/aceitacao.sh` (ou `verify-release.sh`), rodado à mão contra o SHA do dev, fora do check-all e sem a marca de pendente do ADR-0004.

**Why:** a marca é do `cargo test`; M2.2/M2.3 seguem o arranjo da M1.2 (2026-12-19).

**How to apply:**
- "Falha antes da implementação" não prova que o script passa depois. Faça um gerador de referência temporário, fora do repositório, copie para o caminho real no clone, rode a aceitação (9 PASSOU) e apague só esses arquivos.
- "Arquivo versionado" é lido do `HEAD` (`git show HEAD:caminho`, a função `versionado` do `scripts/sbom/aceitacao.sh`), não do índice: `git add` não basta, o auto-teste só enxerga o que está num commit.
- Schema CycloneDX: validador próprio, com sha256 dos schemas da tag upstream e controle negativo, sem depender do `validate.py` do dev.
- Grep em aceitação: em `LC_ALL=C` o `-i` não dobra letra acentuada (use alternância, `n(ã|Ã)o`), e `\b` trata `_` como letra. Sondar com `env -i ... bash` ou `/usr/bin/grep`: o `grep` do shell da ferramenta é uma função e responde diferente (M2.7, `scripts/sbom/test-aceitacao-doc.sh`).
