---
name: aceitacao-rust-pesos
description: Como escrever aceitação no latent-lynx (Rust, should_panic+pendente) com pesos e leitura do DB que o binário grava
metadata:
  type: project
---

Aceitação no latent-lynx é `tests/aceitacao_<id>.rs` só pelo binário, com `#[should_panic(expected = "PENDENTE[A..]")]` + `pendente(id, || asserts)` (ADR-0004). Testes com pesos precisam de `[[test]] required-features = ["candle"]` no Cargo.toml.

**Why:** o arquivo SQLite que o binário grava (`index_manifest`, `documents`) é saída observável e pode ser lido com `rusqlite` (já é dependência); `vec_documents` (vec0) não abre sem a extensão, então não leia. Hoje o binário recusa pesos fora do pin antes de abrir o DB, então coletas do "quando" têm de ser tolerantes (`Option`, sem `unwrap`), senão a falha cai fora do `pendente` e reprova.

**How to apply:**
- "Dado" (indexar com o L6) leva assert fora do `pendente`; o resultado do "quando" só é coletado.
- sha256 de pesos (~470 MB) em debug: calcule uma vez por processo (cache `OnceLock<Mutex<HashMap>>`), com `sha2`/`hex`.
- O ALT vem de `escolher_pesos(id, env LYNX_MODEL_DIR_ALT)`; o L6 de `pesos_ou_pendente`.
- Rode com `--nocapture` e leia cada `PENDENTE[...]` para confirmar que o motivo é o da tarefa; rode também sem as variáveis.
- Reindexar o mesmo JSONL regrava o `index_manifest` (stored>0), confirmado com `--embedder mock` em 2026-12-08.
- O `scripts/check-all.sh` lista os `--test` com pesos explicitamente; o desenho costuma dar ao dev a inclusão do arquivo de aceitação lá.
