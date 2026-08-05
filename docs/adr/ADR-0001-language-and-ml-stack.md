# ADR-0001 — Linguagem e stack de ML

- **Status:** Accepted
- **Data:** 2026-08-04
- **Accepted:** 2026-08-04 (scaffold `feat/rust-scaffold` — `cargo init`, não `cargo new`)

## Contexto
Escolher linguagem + stack respeitando: **air-gapped**, **zero-python**, **sem bloat**, binário auto-contido, e **distinto do ML do Boar** (retrieval ≠ classificação).

## Decisão
- **Linguagem: Rust** — binário único, sem venv/`torch`/`transformers`. Alinha com o `boar_fast_filter` (Rust).
- **ML: `candle`** (HuggingFace, puro-Rust) rodando **`all-MiniLM-L6-v2`** (384-dim, ~22M params).
  - **NÃO `rust-bert`** — arrasta `libtorch` (C++ pesado) = o bloat que recusamos.
  - `ort` (ONNX Runtime) = alternativa aceitável, mas adiciona dependência C → **`candle` preferido**.
- **Store: `sqlite-vec`** via `rusqlite` — embarcado, alinha com o SQLite do Boar. **Sem servidor** (Milvus/Qdrant-server proibidos).
- **Parse: `serde`/`serde_json`** do `.jsonl` (campo **`excerpt`**; consumível via pipe Unix ou arquivo).
- **Pesos do modelo:** bundlar/enviar junto (safetensors) para **air-gap real**; o scaffold pode **mockar** o vetor até o download viabilizar os testes iniciais.

## Consequências
- Binário auto-contido, air-gapped, fail-graceful (sem panic em `.jsonl` malformado).
- Scaffold: **`cargo init`** no repo existente (não `cargo new` — dir não vazio). Aceita só linhas Quati com `excerptStatus == EXCERPT_OK` e `excerpt` não vazio. Embeddings reais atrás da feature Cargo `candle` + `--model-dir` (sem download silencioso); default = mock determinístico.

## Alternativas descartadas
- **Python** (pip/torch/transformers) — bloat, viola zero-python.
- **`rust-bert`** — `libtorch`, viola air-gapped/no-bloat.
- **Milvus/Qdrant (servidor)** — viola local-only.
