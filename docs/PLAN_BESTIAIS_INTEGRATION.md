# Plano: integração do Latent Lynx com as Bestiais

Status: proposta para o operador. Refs #80 (M8), #72 (M6), #81 (M7), #25 (M3), #20 (M4), #83.

Este plano só levanta e ordena. Ele não autoriza código em outro repositório, não ratifica ADR e não muda o contrato `1.0.0`.

## Como foi levantado

Leitura em 2026-12-30, só no branch `main` publicado de cada repositório. "Reproduzido" quer dizer que rodei a mesma chamada contra o binário de debug do Lynx, build padrão (sem `candle`). Nenhum consumidor foi executado de ponta a ponta.

| Repositório | SHA lido |
|---|---|
| latent-lynx (branch `epico/robustez-retrieval-m7`) | `76b0df5` |
| DataBoar/keen-platypus (KP) | `b8ac1fc70c80` |
| DataBoar/carrion-crow | `df049c9e7b04` |
| DataBoar/quirky-quati | `cff39e6366ec` |
| DataBoar/sweeping-squirrel | `991ab31227a8` |
| FabioLeitao/token-saver-pipeline (TSP) | `eb3a7bc66bbc` |
| DataBoar/tidy-tortoise | `27e0dc0ee518` |

## Consumidores e contrato usado hoje

| Quem | Papel | O que usa | Estado |
|---|---|---|---|
| KP `kp-lynx-query` | indexa e consulta | JSONL do Quati, `--query`, envelope `1.0.0` | alinhado ao envelope; semântica desligada por padrão |
| KP `kp-striker` | só indexa | JSONL no formato Quati, pelo stdin | quebrado, por dois motivos |
| Carrion Crow | escreve JSONL e consulta | `{excerpt, id, path}`, `--query` | escrita compatível; consulta quebrada |
| Quirky Quati | produtor | `type=file`, `relPath`, `excerptStatus=EXCERPT_OK` | compatível; não chama o Lynx |
| Sweeping Squirrel | nenhum | interface Go própria, sem chamada ao binário | não é consumidor hoje |
| TSP | nenhum | nada no `main` cita o Lynx | não é consumidor hoje (TSP#58 e TSP#61 abertas) |
| Tidy Tortoise | nenhum | não há chamada entre os dois | o Lynx não emite selo |

O segundo consumidor real que a #80 procura já existe: é o Carrion Crow. A #80 só cita KP, TSP e Quati.

### Evidência

- **KP `kp-lynx-query`** (`fpc/common/kplynxquery.pas`):
  - o embedder cai em `mock` na indexação (`:381-383`) e na consulta (`:464-466`);
  - `--model-dir` não aparece nos argumentos montados (`:384-390`, `:467-475`). Com `KP_LYNX_EMBEDDER=candle`, o Lynx recusa;
  - confere `contract_version` e `kind` (`:511-524`) e lê `locator.path` (`:426-436`);
  - sem `KP_LYNX_BIN`, usa `target/` do clone ou `cargo run` sem `--features candle` (`:163-186`).
- **KP `kp-striker`** (`go/kp-striker/kp_striker.go`):
  - chama só `--db` (`:926`). O padrão da v0.1.0 é `candle`, então sai com exit 1 (KP#545). Reproduzido;
  - envia `excerptStatus: "ok"` e não envia `type` (`:896-920`). O adapter exige `type=file` e `EXCERPT_OK` (`src/quati.rs`). Mesmo com `--embedder mock`, sai com exit 2 e nada é gravado. Reproduzido;
  - a falha só aparece no stdout, e a rodada segue (`:1205-1209`);
  - o teste usa um binário falso e fixa o valor `"ok"` (`kp_striker_test.go:526-558`), por isso não acusa o erro.
- **Carrion Crow** (`scripts/dev/`):
  - `ConvertTo-LynxJsonl.ps1:32-36` grava `excerpt`, `id` e `path`, com o caminho **absoluto** em `path`;
  - `Search-SimilarIncidents.ps1:32` não passa `--embedder` nem `--model-dir`: exit 1, e o script lança erro (`:33`). A chamada ao Lynx foi reproduzida;
  - `:34` trata o envelope inteiro como se fosse a lista de hits e não confere a versão do contrato. Reproduzido em 2027-01-02: com o modelo informado, sai com exit 0 e resultado errado.
- **Quirky Quati**: `inv.ps1:1951` emite `type="file"` e `relPath`; `inv.ps1:1433` emite `EXCERPT_OK`.
- **Sweeping Squirrel**: `internal/sweep/lynx.go:3-7` é uma interface e avisa que o `kp-lynx-query` é outro domínio.
- **Tidy Tortoise**: a tidy-tortoise#35 diz que o Tortoise só arquiva o recibo que o Robin empurra. `nim/tortoise.nim:61-66` só confere 64 caracteres hexadecimais.

## O que está quebrado e de que lado se conserta

| # | Falha | Lado do conserto | Rastreio |
|---|---|---|---|
| Q1 | `kp-striker` sem `--embedder` nem `--model-dir` | KP | KP#545 |
| Q2 | `kp-striker` manda `excerptStatus: "ok"` sem `type` | KP | KP#333 pede registro sem essas chaves; a KP#545 não cita o exit 2 |
| Q3 | `kp-lynx-query` não tem como passar `--model-dir` | KP | falta na KP#545, que só pede conferir o arquivo |
| Q4 | consulta do Crow sem embedder e sem ler `hits` | Crow | carrion-crow#128; a carrion-crow#88 trata do ciclo do corpus |
| Q5 | `path` único no índice: dois registros iguais se sobrescrevem | consumidor já; Lynx na M6.3 | KP#333, #20, #75 |
| Q6 | premissa "o Lynx emite o digest do selo" | Lynx, revendo o escopo | #25, #43 |

Nenhuma destas falhas pede afrouxar o Lynx. Ele falha fechado como o README descreve. Consertar só a Q1 não basta para o `kp-striker` voltar a indexar: a Q2 continua barrando.

## Sequência proposta

### Etapa 0: consertar o que já existe (antes da M6)

1. KP: Q1, Q2 e Q3 na mesma frente. Gate: teste com o binário real da v0.1.0 que falha antes e indexa depois.
2. Crow: Q4. Gate: teste com o envelope `1.0.0` real e com uma versão desconhecida, que tem de ser recusada.
3. Lynx: suíte v2 (Pe decidida; #88), porque muda a régua. A #83 foi decidida em 2027-01-01 (ADR-0012).

Não depende da M6. Cada consumidor muda no próprio repositório.

### M6: contrato com orçamento, escopo e proveniência

| Ordem | Issue | Depende de | Gate de saída |
|---|---|---|---|
| 1 | #73 desenho e ADR (`docs/desenho/M6.1.md`, ADR-0013 aceito) | decisão da #83 (ADR-0012, aceito) | desenho aprovado; fixture do `1.0.0` intacta |
| 2 | #75 filtros e namespaces | #73 | dois projetos não cruzam; filtro ausente não amplia o escopo |
| 2 | #74 contagem de tokens | #73 | limite rígido; estimativa marcada como estimativa |
| 3 | #82 "já vimos isso?" | #73, #75 | limiar explícito; responde "nada parecido" |
| 3 | #76 lexical e híbrido | régua válida (Pe) | só implementa se a medição justificar |
| 3 | #77 incrementalidade | #73 | manifesto continua falhando fechado |

O filtro da #75 vale antes ou durante o KNN. No `sqlite-vec` 0.1.9 fixado, o filtro por subconsulta vale antes do corte (premissa testada em `docs/desenho/M6.1.md`).

### M7: qualidade e limites

- Pré-requisito: a suíte v2 (#88). A #60 e a recomendação do e5 partem da suíte v1, que o parecer do PR #61 contestou (B2 e B3).
- Medir latência, RAM e tamanho de corpus antes de publicar limites. Hoje o benchmark de CPU é um *smoke* de 3 textos.
- Arrumar o rastreio: #78 e #81 estão abertas com o mesmo escopo, e a #79 já fechou. A #80 aponta para #78/#79; falta declarar a épica canônica.

### M3 e M4: finding-set e Squirrel

- M3.1 (#41) pode desenhar sobre `kp-finding.v1`, como o `docs/plano.md` registra na P3. O export unificado do KP#321 continua aberto.
- M3.2 (#42) depende da M3.1. O `ConvertTo-LynxJsonl.ps1` serve de molde de escrita, não de mapeamento de achados.
- M3.3 (#43) fica parada até o operador rever a premissa (Q6).
- M4.1 (#44, #20) é só spike: medir o KNN sobre locators antes de qualquer acoplamento.

### M8: conformance entre consumidores (#80)

Depende da Etapa 0, da #73 e da #75. Entregas:

1. fixtures versionadas do `1.0.0`: válida, versão desconhecida, `kind` errado e lista vazia. O KP já tem um conjunto em `tests/fixtures/lynx-query/`;
2. fluxo caixa-preta por consumidor (KP e Crow), com o binário real no lugar de stub;
3. adapter do TSP (TSP#61) só depois da #73 e da #74, desligado por padrão, com um harness provado.

Gate: dois fluxos reais verdes. Sem eles, registrar a limitação e não anunciar interoperabilidade.

## O que não fazer

- Servidor HTTP, MCP ou serviço residente.
- LLM, geração de texto ou decisão de veredito no Lynx.
- Rede ou download em runtime, inclusive de pesos.
- Selo, assinatura ou handshake emitido pelo Lynx.
- Mudança silenciosa no `1.0.0`, ou aceitar `excerptStatus: "ok"` para acomodar o consumidor.
- Voltar o padrão para `mock` para "consertar" KP ou Crow: esconderia busca sem semântica.
- SDK, federação de índices ou ANN por antecipação.

## Decisões que só o operador toma

| Decisão | Situação | Recomendação |
|---|---|---|
| ADRs 0004, 0005, 0007 e 0008 | os quatro estão `Proposed`, e o código já os segue | ratificar ou apontar o que muda |
| **Pe**: suíte v2 ou aceite escrito da v1 | v2, decidida em 2027-01-02 | desenho em `docs/desenho/M5.3.md` (#88) |
| **Pf**: textos do corpus que citam o T14 | em aberto; suposição do PM é que saem | retirar na v2, sem editar a v1 congelada |
| **#83**: política de `path` | decidida em 2027-01-01 (ADR-0012) | ver abaixo |
| Escopo da #25 e da #43 | premissa contestada pela tidy-tortoise#35 | tirar o selo da M3 |
| ADR-0013: contrato de contexto 2.0.0 | aceito em 2027-01-01 | orçamento em bytes por ora; tokens esperam a TSP#61 (#74) |
| KP#270: ligar o Lynx nos Stages 4 e 5 | opção B (adiar) decidida em 2026-10-10 | manter até o gatilho |

**Sobre a #83.** A remediação sugerida rejeitaria consumidores reais. O Crow grava caminho absoluto, e o prefixo `hash:caminho` proposto na KP#333 usa `:`, fora da lista de caracteres sugerida. Recomendação: declarar `path` como identificador opaco, limitar o tamanho, recusar caracteres de controle e deixar para o consumidor a checagem antes de abrir arquivo. Recusar `..` ou caminho absoluto exige migrar o Crow antes.

## Limites deste levantamento

- A busca por consumidores cobriu a organização DataBoar e o TSP, pela busca de código do GitHub e por leitura. Uso local fora desses repositórios não aparece aqui.
- Nada foi medido sobre qualidade, latência ou economia de tokens.
