# Latent Lynx 🐆

**Camada de vetorização LOCAL do ecossistema das Bestiais Fofas.**
Lê JSONL **source-agnostic** (`excerpt` + `id`/`path`; o inventário do **Quirky Quati** entra via adapter), gera *embeddings* dos excertos e grava num store vetorial local. **Rust · air-gapped · sem LLM.**

## Por quê
Fazer **RAG / busca semântica local** sobre o inventário — **sem exportar o repositório inteiro para LLMs externas a cada consulta**. Indexa uma vez, consulta local e manda pra LLM (se for o caso) só a **fatia relevante** — ou nada. Soberania + custo + privacidade.

## Onde entra (filosofia Unix — uma coisa muito bem)
```
JSONL `{excerpt,id|path}` (Quati = adapter opcional) → Latent Lynx (embeddings) → store vetorial local (sqlite-vec)
```
O Quati continua **só I/O + parsing**; o Lynx **não depende** do schema Quati no núcleo (issue #2).

## Não é um "brain"
O Lynx **não gera texto, não é LLM, não é agêntico**. É **retrieval determinístico** (embeddings = ML para busca). Quando você precisa de um agente (brain), você o alimenta com as fatias que o Lynx achou — mais barato e sem exfiltrar o repo. Nem todo mundo precisa de brain; quase todo mundo precisa de retrieval.

## Distinto do ML do Data Boar — missão e output diferentes
| | Data Boar | Latent Lynx |
|---|---|---|
| **Missão** | **classificar** PII/dados sensíveis | **recuperar** por similaridade semântica |
| **ML** | Random Forest + TF-IDF + DL + sidecar Clojure | embeddings (`all-MiniLM-L6-v2`) |
| **Output** | **findings** (metadado de localização / evidência) | **vetores** + busca por similaridade |

O Lynx **não** detecta PII; o Boar **não** faz busca semântica. **Zero sobreposição.**

## Stack
Rust · [`candle`](https://github.com/huggingface/candle) (HF, puro-Rust) · `all-MiniLM-L6-v2` (384-dim) · `sqlite-vec` via `rusqlite` · `serde`/`serde_json`.

## Status
**Rust + MiniLM forward (feature `candle`).** JSONL agnóstico (`excerpt` + `id`/`path`) ou adapter Quati (`excerptStatus=EXCERPT_OK`) → `MockEmbedder` (default) ou `CandleEmbedder` (safetensors locais, mean-pool + L2, 384-d) → `sqlite-vec`. Pesos: [`models/README.md`](models/README.md). Ver [`DOUTRINA.md`](DOUTRINA.md) + [`docs/adr/ADR-0001`](docs/adr/ADR-0001-language-and-ml-stack.md).

```bash
cargo test
cargo run -- --input fixtures/sample.jsonl --db /tmp/lynx.db
# pipe:  cat fixtures/sample.jsonl | cargo run -- --db /tmp/lynx.db

# KNN query (JSON envelope no stdout — ver docs/ops/QUERY_AND_INDEX_MANIFEST.md):
cargo run -- --input fixtures/sample.jsonl --db /tmp/lynx.db
cargo run -- --db /tmp/lynx.db --query "hello lynx sample" --top-k 3
# → {"contract_version":"1.0.0","kind":"lynx_query_hits","hits":[...]}
```

## Gate local

`scripts/check-all.sh` é o gate **local** (lint + testes + secrets + SAST + deps). CI remoto espelha o tier Rust em [`.github/workflows/ci.yml`](.github/workflows/ci.yml) e o scan de deps em [`.github/workflows/osv-scanner.yml`](.github/workflows/osv-scanner.yml) (issues #13 / #15).

```sh
scripts/check-all.sh                  # tudo
scripts/check-all.sh --skip-security  # só o tier da linguagem
scripts/check-all.sh --security-only  # só o tier de segurança
```

`--skip-security` e `--security-only` são mutuamente exclusivos.

Contrato de saída: **exit 0** = tudo verificado, sem falha · **exit 1** = achou problema real · **exit 2** = ferramenta ausente, cobertura incompleta (**não** é aprovação).

## Origem
Ideia proposta pela **Gemini** (análise de export RAG do quati) → ground-truth verificado por **Claude Code** (campo `.jsonl` = `excerpt` confirmado no `inv.ps1`; `rust-bert`→`candle` corrigido) → decidido pelo **operador** (HITL). Padrão **A.I.I.D.C.O.B.P.P.**: cada modelo pega um detalhe distinto.
