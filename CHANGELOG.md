# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-08

### Added

Retrieval local e air-gapped de excertos. O binário lê JSONL source-agnostic (`excerpt` + `id`/`path`; o inventário do Quirky Quati entra por adapter opcional), gera embeddings e consulta um store vetorial local (`sqlite-vec`). Índice stale falha fechado.

Embeddings MiniLM (`all-MiniLM-L6-v2`) via `candle`, com pesos pinados por SHA-256, atrás de `--features candle` e `--model-dir`. Sem download de pesos em runtime.

Retrieve-only: não gera texto, não é LLM, não é agente.

### Known limitations

- O embedder default é `candle` (MiniLM real, feature `candle` e `--model-dir`). Sem `--model-dir` (ou sem a feature), a CLI falha fechado com `lynx: fatal: embedder=candle requires --model-dir` (ou `--features candle`). O `mock` só roda com `--embedder mock`, para testes.
- Os pesos não vão no git (`models/README.md`; `*.safetensors` está no `.gitignore`). Redistribuição do MiniLM: Apache-2.0, a conferir no bundle.
- Paridade com `sentence-transformers` medida em 1 canário (~1.3e-7 abs, tolerância de cosseno ≥ 0.999). Não é suíte de qualidade de retrieval.
- Benchmark de CPU é smoke (3 textos), não carga.
- **O binário da Release é compilado com `--features candle` e faz busca semântica real. Os pesos não vêm na Release nem são baixados: o operador os põe no `--model-dir`, e o hash é conferido.**
- Fora deste corte: ingest de finding-set e o glue de handshake (#25); scripts de SBOM/proveniência (#21, fase 2 — o ADR dessa frente continua Proposed); Squirrel como consumidor (#20, só a avaliação).
