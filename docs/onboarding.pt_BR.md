# Onboarding — Latent Lynx

Caminho guiado para quem chega no crate: o que ele faz, quickstart prático,
como o pipeline de retrieval mapeia para o código e onde ler as decisões.

> **Se fizer só uma coisa:** indexe `fixtures/sample.jsonl` e rode um `--query`
> no banco local. A recuperação é real; geração de texto não existe aqui.

## O que o Lynx é — e o que não é

O **Latent Lynx** é a **camada de vetorização local** do ecossistema ([`README.md`](../README.md)):
lê JSONL agnóstico (`excerpt` + `id` ou `path`), gera embeddings 384-d e grava num
store **sqlite-vec** embutido para busca KNN. É **só Rust**, **air-gapped** (sem download
de pesos em runtime) e **só recuperação** ([`DOUTRINA.md`](../DOUTRINA.md) §§2–3, [`CHANGELOG.md`](../CHANGELOG.md)).

| Lynx **é** | Lynx **não é** |
|------------|----------------|
| **Recuperação** local determinística (similaridade sobre excertos indexados) | **Brain** / agente / LLM — **não gera texto** ([`README.md`](../README.md)) |
| ML para **busca** (embeddings) | ML para **classificação** (missão do Data Boar: **findings** de PII/sensível) ([`DOUTRINA.md`](../DOUTRINA.md) §4, [`README.md`](../README.md)) |
| Ferramenta Unix no pipe: JSONL → vetores → sqlite-vec | Núcleo de inventário (Quirky Quati = **adapter opcional**) ([`src/input.rs`](../src/input.rs), [`src/quati.rs`](../src/quati.rs)) |
| Local-first; sem servidor vetorial | DB vetorial em nuvem ou call-home ([`DOUTRINA.md`](../DOUTRINA.md) §§5, 7) |

Filosofia e gênese: [`DOUTRINA.md`](../DOUTRINA.md), [`docs/adr/ADR-0000`](adr/ADR-0000-genesis-and-repo-origin.md),
[`docs/adr/ADR-0001`](adr/ADR-0001-language-and-ml-stack.md).

## Pré-requisitos (~2 minutos)

| Ferramenta | Verificação | Motivo |
|------------|-------------|--------|
| Toolchain Rust | `rustc --version`, `cargo --version` | Build e execução ([`Cargo.toml`](../Cargo.toml)) |
| Rede | Não necessária no quickstart | Build default usa `CandleEmbedder` (precisa `--model-dir`); testes usam `--embedder mock` |

Clone o repositório e `cd` na raiz do crate. Os comandos abaixo assumem esse diretório.

## Quickstart (~10 minutos, offline)

Igual aos exemplos do [`README.md`](../README.md). Use um caminho de DB descartável (nunca commitar `*.db`).

### 1. Build e testes

```bash
cargo test
```

### 2. Indexar o fixture de exemplo (semântico, com pesos)

```bash
cargo run --features candle -- --model-dir "$LYNX_MODEL_DIR" --input fixtures/sample.jsonl --db /tmp/lynx.db
```

### 2b. Indexar o fixture de exemplo (só teste, não semântico)

```bash
cargo run -- --embedder mock --input fixtures/sample.jsonl --db /tmp/lynx.db
```

**Stderr observado** (execução representativa neste repo com `--embedder mock`; caminhos podem variar):

```text
lynx: WARN embedder=mock is a test tool (deterministic, not semantic search)
lynx: embedder=mock-sha256-384 db=/tmp/lynx.db
lynx: skip (meta)
lynx: skip (excerptStatus != EXCERPT_OK)
lynx: skip (malformed json: key must be a string at line 1 column 2)
lynx: skip (empty or missing excerpt)
lynx: done accepted=2 stored=2
```

**Stderr observado** (execução semântica com `--features candle --model-dir "$LYNX_MODEL_DIR"`):

```text
lynx: embedder=candle-minilm-l6-v2 db=/tmp/lynx.db
lynx: skip (meta)
lynx: skip (excerptStatus != EXCERPT_OK)
lynx: skip (malformed json: key must be a string at line 1 column 2)
lynx: skip (empty or missing excerpt)
lynx: done accepted=2 stored=2
```

O fixture inclui linhas inválidas de propósito; o Lynx **pula** e continua
([`src/input.rs`](../src/input.rs) `iter_jsonl_limited`, [`fixtures/sample.jsonl`](../fixtures/sample.jsonl)).

### 3. Consulta (KNN, semântico com pesos)

```bash
cargo run --features candle -- --model-dir "$LYNX_MODEL_DIR" --db /tmp/lynx.db --query "hello lynx sample" --top-k 3
```

### 3b. Consulta (KNN, só teste, não semântico)

```bash
cargo run -- --embedder mock --db /tmp/lynx.db --query "hello lynx sample" --top-k 3
```

**Stderr observado** (execução de teste com `--embedder mock`):

```text
lynx: WARN embedder=mock is a test tool (deterministic, not semantic search)
lynx: query mode embedder=mock-sha256-384 db=/tmp/lynx.db top_k=3
```

**Stderr observado** (execução semântica com `--features candle --model-dir "$LYNX_MODEL_DIR"`):

```text
lynx: query mode embedder=candle-minilm-l6-v2 db=/tmp/lynx.db top_k=3
```

**Stdout observado** (um objeto JSON + newline; resumido):

```json
{"contract_version":"1.0.0","kind":"lynx_query_hits","hits":[
  {"id":"a.txt","excerpt":"hello lynx sample CPF 000.000.000-00\n",...,"score":0.0599,"distance":15.699,...},
  {"id":"b.md","excerpt":"second file about embeddings\n",...}
]}
```

`--query` **não** reindexa; `--input` é ignorado com aviso no stderr
([`src/main.rs`](../src/main.rs) `run_query`). Envelope completo: [`README.md`](../README.md) § Contrato `--query`
e [`docs/ops/QUERY_AND_INDEX_MANIFEST.md`](ops/QUERY_AND_INDEX_MANIFEST.md).

Pipe opcional (stdin em vez de `--input`; semântico com pesos):

```bash
cat fixtures/sample.jsonl | cargo run --features candle -- --model-dir "$LYNX_MODEL_DIR" --db /tmp/lynx.db
```

Pipe opcional (só teste, não semântico):

```bash
cat fixtures/sample.jsonl | cargo run -- --embedder mock --db /tmp/lynx.db
```

## Pipeline: JSONL → embeddings → sqlite-vec → KNN

Fluxo que o CLI implementa ([`src/main.rs`](../src/main.rs)):

```text
  fixtures/sample.jsonl (ou stdin)
           │
           ▼
  ┌─────────────────────────────────────┐
  │ Ingestão: iter_jsonl_limited      │  src/input.rs
  │  • agnóstico {excerpt, id|path}   │  Quati opcional → src/quati.rs
  │  • teto de bytes por registro     │
  └─────────────────────────────────────┘
           │ AcceptedRecord
           ▼
  ┌─────────────────────────────────────┐
  │ Embed: Embedder::embed (384-d)      │  src/embed.rs
  │  • default: CandleEmbedder (feature `candle`, `--model-dir`) │  make_embedder
  │  • só teste: MockEmbedder (`--embedder mock`) │
  └─────────────────────────────────────┘
           │ Vec<f32>
           ▼
  ┌─────────────────────────────────────┐
  │ Store: upsert + tabela vec0         │  src/store.rs
  │  • documents (path, excerpt, …)   │  open(), upsert(), write_manifest()
  │  • vec_documents (KNN sqlite-vec)   │
  └─────────────────────────────────────┘
           │
           ▼ (após index, manifesto gravado)
  ┌─────────────────────────────────────┐
  │ Query: embed da pergunta → KNN      │  main.rs run_query
  │  • check_index_fresh (manifesto)    │  store.rs query()
  │  • envelope JSON no stdout          │
  └─────────────────────────────────────┘
```

**Indexação:** `run_index` → `process_one` (hash SHA-256 do excerpt), upsert de metadados e vetor, linhas de fingerprint, depois `write_manifest` se `stored > 0` ([`src/main.rs`](../src/main.rs), [`src/store.rs`](../src/store.rs)).

**Consulta:** `make_embedder` → `check_index_fresh` → `embed(query)` → `store::query` (distância L2 via sqlite-vec `MATCH` + `k`) → `build_query_response` ([`src/store.rs`](../src/store.rs) `query`, [`src/main.rs`](../src/main.rs) `distance_to_score`).

## O que é RAG? (este repo como metade viva da recuperação)

**RAG (Retrieval-Augmented Generation)** em alto nível são duas etapas:

1. **Recuperação** — encontrar os trechos mais relevantes para uma pergunta.
2. **Geração** — um LLM (ou outro gerador) lê esses trechos e produz a resposta.

**O Latent Lynx implementa só a etapa 1.** Indexa excertos uma vez e devolve os vizinhos
mais próximos para o texto da consulta. **Não há** geração neste binário: sem prompts,
sem tokens de saída, sem API de LLM ([`DOUTRINA.md`](../DOUTRINA.md) §3, [`CHANGELOG.md`](../CHANGELOG.md)).

Mapeamento concreto:

| Etapa RAG | No Lynx v0.1.0 |
|-----------|----------------|
| Chunking / corpus | Um registro JSONL → um excerpt (`chunk_strategy`: `whole-excerpt-v1`) ([`src/store.rs`](../src/store.rs)) |
| Embedding | `Embedder::embed` ([`src/embed.rs`](../src/embed.rs)) |
| Índice vetorial | `vec_documents` via sqlite-vec ([`src/store.rs`](../src/store.rs)) |
| Recuperação | `--query` → envelope `lynx_query_hits` ([`src/main.rs`](../src/main.rs)) |
| Geração | **Fora de escopo** — consumidores downstream (ex.: Keen Platypus) podem usar os hits |

Por que retrieval local importa no roster: [`README.md`](../README.md) (soberania, custo, privacidade) — indexa uma vez, consulta local, repassa só **fatias** se quiser.

## Status honesto (v0.1.0)

Não use retrieval com mock como prova de qualidade semântica.

| Tópico | Realidade neste repo |
|--------|----------------------|
| Embedder default | **`CandleEmbedder`** (`candle-minilm-l6-v2`): semântica MiniLM real, feature `candle`, `--model-dir` com safetensors locais; **sem download silencioso** ([`src/embed.rs`](../src/embed.rs), [`CHANGELOG.md`](../CHANGELOG.md)) |
| Embedder só teste | **`MockEmbedder`** (`mock-sha256-384`): floats derivados de SHA-256, **não** semântica MiniLM; `--embedder mock` explícito ([`src/embed.rs`](../src/embed.rs), [`CHANGELOG.md`](../CHANGELOG.md)) |
| Retrieval semântico | **`CandleEmbedder`**: `all-MiniLM-L6-v2`, feature `candle`, `--model-dir` com safetensors locais; **sem download silencioso** ([`Cargo.toml`](../Cargo.toml), [`src/embed.rs`](../src/embed.rs)) |
| Escopo da versão | **0.1.0** — retrieval air-gapped, índice stale falha fechado; limites em [`CHANGELOG.md`](../CHANGELOG.md) |
| Consumidores | Integração conhecida: Keen Platypus Stage 5 (`kp-lynx-query`) no [`README.md`](../README.md) — coordenação do envelope em [`docs/ops/QUERY_AND_INDEX_MANIFEST.md`](ops/QUERY_AND_INDEX_MANIFEST.md) |

Pesos: [`models/README.md`](../models/README.md). Ameaça de cópia do DB: [`README.md`](../README.md) § Ameaça do store.

## Envelope `--query` e manifesto de índice (leia nos outros docs)

Não duplique o contrato inteiro aqui:

- **Stdout de `--query`** — versão `1.0.0`, `kind: lynx_query_hits`, campos dos hits, exit codes: [`README.md`](../README.md) e [`docs/ops/QUERY_AND_INDEX_MANIFEST.md`](ops/QUERY_AND_INDEX_MANIFEST.md).
- **Manifesto de índice** — `embed_model`, `embed_weights_sha256` opcional, `source_fingerprint`, detecção de stale: [`docs/ops/QUERY_AND_INDEX_MANIFEST.md`](ops/QUERY_AND_INDEX_MANIFEST.md), código em [`src/store.rs`](../src/store.rs) `check_index_fresh` / `write_manifest`.

## Gate local e ADRs

Antes de push ou PR, rode o gate local ([`.cursor/rules/check-all-gate.mdc`](../.cursor/rules/check-all-gate.mdc)):

```sh
scripts/check-all.sh                  # completo
scripts/check-all.sh --skip-security  # só tier Rust (não é prova pré-push)
scripts/check-all.sh --security-only  # só segurança
```

Exit **0** = verde · **1** = falha real · **2** = ferramenta ausente (não é aprovação). CI espelha Rust/deps conforme [`README.md`](../README.md) § Gate local.

**Decisões de arquitetura (depois do quickstart):**

| Doc | Assunto |
|-----|---------|
| [`docs/adr/ADR-0000`](adr/ADR-0000-genesis-and-repo-origin.md) | Por que o repo existe |
| [`docs/adr/ADR-0001`](adr/ADR-0001-language-and-ml-stack.md) | Rust, candle, sqlite-vec |
| [`docs/adr/ADR-0002`](adr/ADR-0002-umadr-canonical-reference-stub.md) | Ponteiros UMADR |
| [`DOUTRINA.md`](../DOUTRINA.md) | Princípios invioláveis |
| [`AGENTS.md`](../AGENTS.md) | Operação para agentes/operador |

Versão em inglês (canônica): [`docs/onboarding.md`](onboarding.md).
