# ADR-0000 — Gênese e origem do repositório

- **Status:** Accepted
- **Data:** 2026-08-04

## Contexto
O ecossistema (Data Boar, Quirky Quati, Carrion Crow, Resolute Rikki, Homing Robin…) precisa de **RAG / busca semântica local** — para parar de **exportar o repositório inteiro para LLMs externas** a cada consulta (custo, privacidade, soberania). Acoplar ML ao Quirky Quati **violaria** a separação de responsabilidades e incharia o script PowerShell (`inv.ps1`).

## Decisão
Criar o **Latent Lynx** como **bestial separada**: a camada de vetorização local. Rust, air-gapped, sem LLM. Lê o `.jsonl` do Quati (campo `excerpt`) → embeddings → store vetorial local.

## Origem (A.I.I.D.C.O.B.P.P.)
- **Gemini** propôs a arquitetura (análise de um export RAG do repo via `quirky-quati/inv.ps1`).
- **Claude Code** verificou o ground-truth: confirmou o campo `.jsonl` = `excerpt` no `inv.ps1`; corrigiu `rust-bert`→`candle` (`libtorch` fere o air-gapped).
- **Operador** (HITL) decidiu criar.
- Padrão registrado: **cada modelo pega um detalhe distinto** — diversidade de viés, não redundância.

## Consequências
- Novo repo **privado** (OPSEC dos bestiais: só `data-boar` e `data-boar-site` são públicos).
- O **Quati permanece imutável** (só I/O + parsing).
- Linguagem e stack de ML: ver **ADR-0001**.
