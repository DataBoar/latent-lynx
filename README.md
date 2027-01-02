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

3. **Paridade com `sentence-transformers`:** a paridade foi medida nos 3 modelos do registro com 22 textos cada (cosseno 1,000000 contra o `sentence-transformers` 6.3.0, `tests/minilm_parity.rs`). **Não é suíte de qualidade de retrieval.** Para isso existe a suíte de retrieval (M5.3), que congela corpus e consultas e mede recall@1/5 e mrr@10 por fatia (pt-pt, en-pt, en-en). O resultado está no item 5.

4. **Benchmark de CPU:** *smoke* de 3 textos. Não é carga.

5. **Modelo para pt-BR: nenhum recomendado.** A suíte de retrieval versão 2 (200 registros fictícios, 120 consultas, 40 por fatia) mediu os 3 modelos do registro, e nenhum candidato passou na regra fixada antes da medição. O padrão continua sendo o `candle-minilm-l6-v2` (L6), que **quase não acha nada em português** quando a consulta não repete as palavras do texto. Os outros dois ficam disponíveis por `--model-dir`. Escolha pela tabela, conforme o seu uso:

| Modelo | pt-pt mrr@10 | en-pt mrr@10 | en-en mrr@10 | Pico RAM |
|---|---:|---:|---:|---:|
| candle-minilm-l6-v2 (L6, baseline) | 0,0358 | 0,0915 | 0,6283 | 187 MB |
| candle-paraphrase-multilingual-minilm-l12-v2 (L12) | 0,2900 | 0,4103 | 0,2378 | 1 192 MB |
| candle-multilingual-e5-small (e5) | 0,2536 | 0,1317 | 0,4333 | 1 199 MB |

A fatia é o idioma da consulta e o do texto procurado: `en-pt` é consulta em inglês com resposta em português. O corpus mistura os dois idiomas.

**Regra aplicada:** ganho de ao menos +0,10 em `pt-pt` e em `en-pt`, perda de no máximo 0,05 em `en-en`, `recall@5` em `en-en` no máximo 1/40 abaixo do L6, e as 4 consultas da issue #56 no top 3.

- **L12:** ganha em português (+0,254 e +0,319), mas perde 0,390 em `en-en`. Em 27 das 40 consultas em inglês, o primeiro resultado vem em português. Duas das 4 consultas da #56 ficam fora do top 3.
- **e5:** ganha em `pt-pt` (+0,218), mas só +0,040 em `en-pt`, e perde 0,195 em `en-en`. Três das 4 consultas da #56 ficam fora do top 3.

**Limites da medição:** os números não se comparam com os da v1, que tinha defeito (#60, #88). O corpus é pequeno, e um agente de IA escreveu os textos; outro conferiu o gabarito às cegas. Quase nenhuma consulta repete palavras da resposta, então a suíte é mais difícil que uma busca comum. As médias foram reproduzidas fora do Lynx, com a biblioteca `transformers` e os mesmos pesos. Detalhes em [`docs/desenho/M5.3.md`](docs/desenho/M5.3.md).

**Truncamento e pooling não verificados contra `modules.json` oficial:** o truncamento explícito (128 tokens L6/L12, 512 e5) e o mean-pooling L2 não foram conferidos contra a configuração oficial do `modules.json` do `sentence-transformers`. O operador deve validar antes de usar em produção.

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
| Arquivo `--db` não existe (diretório pai existe) | `--query` | vazio | `lynx: fatal: missing_index_manifest`. A consulta não cria o arquivo | 1 |
| Manifesto gravado por um Lynx mais novo | index ou `--query` | vazio | `lynx: fatal: index_schema_unsupported: index=… supported=…` | 1 |
| Erro de leitura no meio da entrada | index | vazio | `lynx: fatal: read input: …`. Nada é gravado | 1 |
| `path`/`id` com mais de 4096 bytes ou com caractere de controle | index | vazio | `lynx: skip (path/id too long)` ou `lynx: skip (control character in path/id)`. A linha é pulada | 2 se nenhuma linha foi aceita; 0 se outra linha gravou |
| Diretório de `--db` não existe | `--query` ou index | vazio | `lynx: fatal: open db: …` | 1 |
| Embedder ou hash de pesos diverge do manifesto | `--query` | vazio | `lynx: fatal: stale_index:embedder_mismatch:…` ou `stale_index:weights_sha256_mismatch:…` | 1 |
| Indexar num `--db` criado com outro embedder ou outros pesos | index | vazio | `lynx: fatal: index_model_mismatch:embedder: …` ou `index_model_mismatch:weights_sha256: …` (use um `--db` novo) | 1 |
| Indexar num `--db` que tem vetores e não tem manifesto | index | vazio | `lynx: fatal: index_model_unknown: …` (use um `--db` novo) | 1 |
| Build sem feature `candle`, `--embedder` ausente ou `candle` | index ou `--query` | vazio | `lynx: fatal: embedder=candle requires building with \`--features candle\` (see models/README.md)` | 1 |
| Build com feature `candle`, `--embedder` ausente ou `candle`, sem `--model-dir` | index ou `--query` | vazio | `lynx: fatal: embedder=candle requires --model-dir (air-gap: no silent download)` | 1 |
| `--embedder` vazio ou valor desconhecido | index ou `--query` | vazio | `lynx: fatal: unknown embedder '<valor>' (use mock|candle)` | 1 |
| Record acima de `--max-record-bytes` (default 8 MiB) | index | vazio | `lynx: skip (record too large: N bytes > M)` por linha. Sem exit próprio: a linha é pulada | 2 se nenhuma linha foi aceita; 0 se outra linha gravou |
| Nenhuma linha aceita (`excerpt` + `id`/`path`; Quati exige `EXCERPT_OK`) | index | vazio | `lynx: no accepted records …` | 2 |
| Linhas aceitas, nenhuma gravada | index | vazio | `lynx: done accepted=N stored=0` | 3 |

### Contrato `2.0.0`: escopo, procedência e orçamento

Opcional, pedido por flag. Sem `--contract`, a saída continua a `1.0.0` acima.

```sh
latent-lynx --db docs.db --namespace meu-projeto --input docs.jsonl --model-dir <dir>
latent-lynx --db docs.db --namespace meu-projeto --query "como restaurar o backup" --model-dir <dir> \
  --contract 2.0.0 --corpus docs --top-k 20 --budget 8000 --budget-unit utf8-bytes
```

- **Um namespace por `--db`.** Consulta ou indexação com outro namespace é recusada. É uma trava contra engano, não controle de acesso: quem lê o arquivo lê tudo.
- **Filtros** `--corpus`, `--source` e `--path-prefix` valem antes do corte do `--top-k`. `corpus` e `source` são campos opcionais do registro, lidos só quando a indexação recebe `--namespace`.
- **`--budget` é limite rígido** sobre a soma dos trechos. Trecho que não cabe vai para `rejected`, nunca é cortado. A conta não inclui o JSON nem o texto que o consumidor acrescenta.
- **Só `utf8-bytes` por enquanto.** `tokens` exige um perfil de contagem fixado, e nenhum foi registrado ainda: a CLI recusa em vez de estimar.
- O texto recuperado é dado não confiável: não o trate como instrução.

Campos e erros: [`docs/desenho/M6.1.md`](docs/desenho/M6.1.md).

`--top-k` vai até 4096, o limite do `sqlite-vec`. Acima disso, a consulta sai com 1.

A indexação é atômica: se a execução cair, o índice anterior continua inteiro, e uma consulta feita durante a indexação lê o índice anterior (ADR-0011).

`--allow-stale-index` troca a recusa `stale_index` por `lynx: WARN stale_index:…` e segue (exit 0 se o KNN rodar).

## Ameaça do store

Quem copia `lynx.db` leva o mapa semântico dos excertos **e o texto** (`documents.excerpt`), mais o vetor. O MiniLM não redige. Redação acontece antes, no Keen Platypus, no Quati ou no Boar — não neste binário. O `open` cria o arquivo com o umask do processo; o Lynx não aperta permissão. Não commitar o db (`.gitignore` já cobre `*.db` / `*.sqlite`). Trate o arquivo como dado sensível no disco.

`path`/`id` é um identificador opaco, devolvido como veio: pode ser absoluto ou ter `..`. O Lynx nunca abre esse caminho. Quem consome o `--query` confere o valor antes de usá-lo para abrir um arquivo (ADR-0012).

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
