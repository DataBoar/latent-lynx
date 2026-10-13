# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-10-03

### Added

Retrieval local e air-gapped de excertos. O binário lê JSONL source-agnostic (`excerpt` + `id`/`path`; o inventário do Quirky Quati entra por adapter opcional), gera embeddings e consulta um store vetorial local (`sqlite-vec`). Índice stale falha fechado.

Embeddings MiniLM (`all-MiniLM-L6-v2`) via `candle`, com pesos pinados por SHA-256, atrás de `--features candle` e `--model-dir`. Sem download de pesos em runtime.

Retrieve-only: não gera texto, não é LLM, não é agente.

### Known limitations

- O embedder default é `mock` (SHA-256 do texto em 384 floats, não semântico). Serve a scaffold e teste. Retrieval semântico real exige `--features candle` e `--model-dir` com os pesos locais.
- Os pesos não vão no git (`models/README.md`; `*.safetensors` está no `.gitignore`). Redistribuição do MiniLM: Apache-2.0, a conferir no bundle.
- Paridade com `sentence-transformers` medida em 1 canário (~1.3e-7 abs, tolerância de cosseno ≥ 0.999). Não é suíte de qualidade de retrieval.
- Benchmark de CPU é smoke (3 textos), não carga.
- Fora deste corte: ingest de finding-set e o glue de handshake (#25); scripts de SBOM/proveniência (#21, fase 2 — o ADR dessa frente continua Proposed); Squirrel como consumidor (#20, só a avaliação).
