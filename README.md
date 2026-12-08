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
**Retrieval local utilizável.** Não é brain. Não detecta PII. Consumidor conhecido: Keen Platypus Stage 5 (`kp-lynx-query`).

JSONL agnóstico (`excerpt` + `id`/`path`) ou adapter Quati (`excerptStatus=EXCERPT_OK`) → `CandleEmbedder` (padrão; feature `candle` e `--model-dir`) ou `MockEmbedder` (só com `--embedder mock`, para testes) → `sqlite-vec`. Pesos: [`models/README.md`](models/README.md). Ver [`DOUTRINA.md`](DOUTRINA.md) + [`docs/adr/ADR-0001`](docs/adr/ADR-0001-language-and-ml-stack.md).

**Não é:** não classifica PII (Boar); não é agente (Zero/Strix); não sobe vetor pra nuvem.

## Escopo da v0.1

embeda e recupera localmente, offline, com pesos pinados e verificados; retrieve-only (não gera texto, não é LLM, não é agente).

### Ressalvas

1. **Embedder padrão:** o binário publicado é compilado com `--features candle` e usa `CandleEmbedder` por padrão. O `MockEmbedder` (hash SHA-256 do texto em 384 floats, **não semântico**) só roda com `--embedder mock` explícito, para testes. Sem a feature `candle` ou sem `--model-dir`, a CLI falha fechado.

2. **Pesos fora do git:** os arquivos `.safetensors` do MiniLM não entram no repositório (`.gitignore`). O operador os coloca no diretório apontado por `--model-dir`; o hash SHA-256 é conferido na carga (`models/README.md`).

3. **Paridade com `sentence-transformers`:** medida em 1 canário (~1,3e-7 abs, cosseno ≥ 0,999). Não é suíte de qualidade de retrieval.

4. **Benchmark de CPU:** *smoke* de 3 textos. Não é carga.

### Binário da Release

O binário da Release é compilado com `--features candle` e faz busca semântica real com `--model-dir <dir>`. Os pesos não vêm na Release nem são baixados: o operador os põe no diretório, e o hash é conferido ([`models/README.md`](models/README.md)).

### Consumidor

`kp-lynx-query` (Keen Platypus) consome o `--query`; a adaptação dele ao contrato `1.0.0` é do consumidor e não bloqueia esta versão.

```bash
cargo test
cargo run --features candle -- --model-dir "$LYNX_MODEL_DIR" --input fixtures/sample.jsonl --db /tmp/lynx.db
# pipe:  cat fixtures/sample.jsonl | cargo run --features candle -- --model-dir "$LYNX_MODEL_DIR" --db /tmp/lynx.db

cargo run --features candle -- --model-dir "$LYNX_MODEL_DIR" --db /tmp/lynx.db --query "hello lynx sample" --top-k 3

# só teste, não semântico:
cargo run -- --embedder mock --input fixtures/sample.jsonl --db /tmp/lynx.db
```

## Contrato `--query`

`--query` não indexa. Diagnóstico vai para stderr. O stdout é um único objeto JSON e uma newline (contrato `1.0.0`, issue #22). `--top-k` default é 5. `--input` é ignorado nesse modo (aviso no stderr).

```json
{
  "contract_version": "1.0.0",
  "kind": "lynx_query_hits",
  "hits": [
    {
      "id": "a.txt",
      "excerpt": "hello lynx sample",
      "locator": { "path": "a.txt", "chunk_index": 0 },
      "score": 0.8,
      "distance": 0.25,
      "chunk_index": 0
    }
  ]
}
```

`score` = `1 / (1 + distance)` (L2 do sqlite-vec; maior = mais perto). `parent_id` sai do JSON quando é nulo. O manifesto de índice (embedder, fingerprint) está em [`docs/ops/QUERY_AND_INDEX_MANIFEST.md`](docs/ops/QUERY_AND_INDEX_MANIFEST.md).

| Caso | Modo | stdout | stderr | exit |
|---|---|---|---|---|
| KNN ok | `--query` | envelope `kind: lynx_query_hits` | `lynx: query mode embedder=… db=… top_k=…` | 0 |
| `--query` vazio ou só espaços | `--query` | vazio | `lynx: fatal: --query must be non-empty` | 1 |
| Arquivo `--db` não existe (diretório pai existe) | `--query` | vazio | `lynx: fatal: missing_index_manifest` — `open` cria o arquivo e a consulta recusa índice sem manifesto | 1 |
| Diretório de `--db` não existe | `--query` ou index | vazio | `lynx: fatal: open db: …` | 1 |
| Embedder ou hash de pesos diverge do manifesto | `--query` | vazio | `lynx: fatal: stale_index:embedder_mismatch:…` ou `stale_index:weights_sha256_mismatch:…` | 1 |
| Build sem feature `candle`, `--embedder` ausente ou `candle` | index ou `--query` | vazio | `lynx: fatal: embedder=candle requires building with \`--features candle\` (see models/README.md)` | 1 |
| Build com feature `candle`, `--embedder` ausente ou `candle`, sem `--model-dir` | index ou `--query` | vazio | `lynx: fatal: embedder=candle requires --model-dir (air-gap: no silent download)` | 1 |
| `--embedder` vazio ou valor desconhecido | index ou `--query` | vazio | `lynx: fatal: unknown embedder '<valor>' (use mock|candle)` | 1 |
| Record acima de `--max-record-bytes` (default 8 MiB) | index | vazio | `lynx: skip (record too large: N bytes > M)` por linha. Sem exit próprio: a linha é pulada | 2 se nenhuma linha foi aceita; 0 se outra linha gravou |
| Nenhuma linha aceita (`excerpt` + `id`/`path`; Quati exige `EXCERPT_OK`) | index | vazio | `lynx: no accepted records …` | 2 |
| Linhas aceitas, nenhuma gravada | index | vazio | `lynx: done accepted=N stored=0` | 3 |

`--allow-stale-index` troca a recusa `stale_index` por `lynx: WARN stale_index:…` e segue (exit 0 se o KNN rodar).

## Ameaça do store

Quem copia `lynx.db` leva o mapa semântico dos excertos **e o texto** (`documents.excerpt`), mais o vetor. O MiniLM não redige. Redação acontece antes, no Keen Platypus, no Quati ou no Boar — não neste binário. O `open` cria o arquivo com o umask do processo; o Lynx não aperta permissão. Não commitar o db (`.gitignore` já cobre `*.db` / `*.sqlite`). Trate o arquivo como dado sensível no disco.

## Gate local

`scripts/check-all.sh` é o gate **local** (lint + testes + secrets + SAST + deps). CI remoto espelha o tier Rust em [`.github/workflows/ci.yml`](.github/workflows/ci.yml) e o scan de deps em [`.github/workflows/osv-scanner.yml`](.github/workflows/osv-scanner.yml) (issues #13 / #15).

```sh
scripts/check-all.sh                  # tudo
scripts/check-all.sh --skip-security  # só o tier da linguagem
scripts/check-all.sh --security-only  # só o tier de segurança
```

`--skip-security` e `--security-only` são mutuamente exclusivos.

Contrato de saída: **exit 0** = tudo verificado, sem falha · **exit 1** = achou problema real · **exit 2** = ferramenta ausente, cobertura incompleta (**não** é aprovação).

## Documentação

- Onboarding guiado: [`docs/onboarding.md`](docs/onboarding.md) · [`docs/onboarding.pt_BR.md`](docs/onboarding.pt_BR.md)
- Release CI: [`docs/ops/RELEASE.md`](docs/ops/RELEASE.md)

## Origem
Ideia proposta pela **Gemini** (análise de export RAG do quati) → ground-truth verificado por **Claude Code** (campo `.jsonl` = `excerpt` confirmado no `inv.ps1`; `rust-bert`→`candle` corrigido) → decidido pelo **operador** (HITL). Padrão **A.I.I.D.C.O.B.P.P.**: cada modelo pega um detalhe distinto.
