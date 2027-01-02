# Decisões técnicas do Latent Lynx

Registro das decisões de arquitetura (ADR). **O texto de cada decisão fica no arquivo dela, em `docs/adr/`.** Este documento é o índice e o resumo, no formato do time: número, título, data, status, quem decidiu, contexto, decisão e consequências.

Regras do registro (ADR-0002):
- **Numeração:** `ADR-NNNN`, com quatro dígitos e uma série só (a do `docs/adr/`). Não há uma segunda série neste arquivo.
- **Arquivo:** `docs/adr/ADR-NNNN-kebab-synopsis.md`, com o corpo em inglês a partir do ADR-0002. O 0000 e o 0001 ficam em português, como foram escritos, e não são reescritos.
- **Status:** `Proposed` até o operador ratificar; depois `Accepted`, ou `Superseded by ADR-NNNN`. Uma decisão técnica do arquiteto entra como `Proposed`. Só uma resposta do operador a torna `Accepted`.
- **Mudança:** uma decisão aceita não é reescrita. Ela ganha uma entrada datada no "Status history" ou uma emenda datada (como a do ADR-0003), ou é substituída por um ADR novo.
- Um desenho que tome uma decisão nova registra o ADR no mesmo PR do desenho e atualiza esta tabela.

## Índice

| ADR | Título | Data | Status | Quem decidiu |
|---|---|---|---|---|
| [ADR-0000](adr/ADR-0000-genesis-and-repo-origin.md) | Gênese e origem do repositório | 2026-08-04 | Accepted | operador |
| [ADR-0001](adr/ADR-0001-language-and-ml-stack.md) | Linguagem e stack de ML | 2026-08-04 | Accepted | operador |
| [ADR-0002](adr/ADR-0002-umadr-canonical-reference-stub.md) | Referência canônica da UMADR | 2026-09-18 | Accepted | operador |
| [ADR-0003](adr/ADR-0003-dual-cyclonedx-sbom-provenance.md) | Dois SBOMs CycloneDX e procedência do build, sem contêiner | 2026-10-02 | Accepted em 2026-12-07, com emenda | operador (P2; emenda pela P4) |
| [ADR-0004](adr/ADR-0004-pending-acceptance-test-marker.md) | Teste de aceitação pendente em Rust: `should_panic` e `pendente` | 2026-12-07 | Proposed | arquiteto-senior; falta a ratificação do operador |
| [ADR-0005](adr/ADR-0005-minimal-tag-release-pipeline.md) | Release mínimo disparado por tag | 2026-12-07 | Proposed | arquiteto-senior; falta a ratificação do operador |
| [ADR-0006](adr/ADR-0006-published-binary-built-with-candle.md) | O binário publicado é compilado com `--features candle` | 2026-12-07 | Accepted | operador (P4) |
| [ADR-0007](adr/ADR-0007-default-embedder-candle-explicit-mock.md) | O padrão da CLI é o `candle`; o `mock` só roda quando pedido | 2026-12-07 | Proposed | operador (item 1, P5); itens 2 a 5: arquiteto-senior, falta a ratificação |
| [ADR-0008](adr/ADR-0008-model-registry-and-index-model-guard.md) | Registro fechado de modelos, id e hash do modelo no manifesto e nenhuma mistura de modelos no store | 2026-12-08 | Proposed | arquiteto-senior; falta a ratificação do operador |
| [ADR-0009](adr/ADR-0009-application-sbom-generation-parameters.md) | SBOM das dependências: gerador fixado, escopo do `Cargo.lock` inteiro e normalização | 2026-12-18 | Accepted em 2026-12-18, com emenda de 2026-12-19 | operador, no chat |
| [ADR-0010](adr/ADR-0010-runtime-sbom-and-release-digest.md) | SBOM do binário: identidade do executável, versionado sem digest, cópia de release com digest | 2026-12-18 | Accepted em 2026-12-18 | operador, no chat (inclusive a leitura do T2.2) |
| [ADR-0011](adr/ADR-0011-atomic-index-run-and-non-writing-query.md) | Indexação atômica e consulta que não escreve | 2026-12-30 | Accepted | operador, no chat, 2027-01-01 |
| [ADR-0012](adr/ADR-0012-path-is-an-opaque-identifier.md) | `path`/`id` é identificador opaco, com limite de tamanho e sem caractere de controle | 2026-12-30 | Accepted | operador, no chat, 2027-01-01 |
| [ADR-0013](adr/ADR-0013-scoped-context-contract.md) | Contrato de contexto 2.0.0, um namespace por índice e orçamento guloso por rank | 2027-01-01 | Accepted | operador, no chat, 2027-01-01 |

## Resumos

### ADR-0000: Gênese e origem do repositório
- **Data:** 2026-08-04 · **Status:** Accepted · **Quem decidiu:** operador (proposta do Gemini, verificação do Claude Code).
- **Contexto:** o ecossistema precisa de busca semântica local para parar de exportar o repositório inteiro para LLMs externas. Pôr ML no Quirky Quati quebraria a separação de responsabilidades.
- **Decisão:** criar o Latent Lynx como projeto separado: vetorização local, em Rust, air-gapped e sem LLM, que lê o `excerpt` do JSONL do Quati.
- **Consequências:** repositório privado; o Quati continua imutável; a stack fica no ADR-0001.

### ADR-0001: Linguagem e stack de ML
- **Data:** 2026-08-04 · **Status:** Accepted · **Quem decidiu:** operador.
- **Contexto:** air-gapped, sem Python, sem inchaço, binário auto-contido e distinto do ML do Data Boar.
- **Decisão:** Rust; `candle` com `all-MiniLM-L6-v2` (384 dimensões), nunca `rust-bert`/`libtorch`; `sqlite-vec` pelo `rusqlite`, sem servidor; `serde_json` para o JSONL; pesos locais, sem download silencioso; o `candle` atrás de uma feature Cargo, com um `mock` determinístico no build padrão.
- **Consequências:** binário auto-contido que não entra em pânico com JSONL malformado. O ADR-0006 restringe o `mock` a ferramenta de teste.

### ADR-0002: Referência canônica da UMADR
- **Data:** 2026-09-18 · **Status:** Accepted · **Quem decidiu:** operador.
- **Contexto:** o repositório não apontava para a constituição UMADR do Data Boar.
- **Decisão:** a regência é a dos ADRs canônicos do data-boar (0000, 0045, 0079, 0055, 0061 e a 0092 proposta, sobre agrupar PRs). Os ADRs novos usam quatro dígitos, corpo em inglês e o status `Proposed` até a ratificação. O 0000 e o 0001 não são reescritos.
- **Consequências:** os agentes seguem os mesmos eixos de prioridade do projeto principal, e os links acompanham o repositório canônico.

### ADR-0003: Dois SBOMs CycloneDX e procedência do build, sem contêiner
- **Data:** 2026-10-02 · **Status:** Accepted em 2026-12-07 (resposta do operador à P2, tarefa M2.1, #36), com uma emenda da mesma data · **Quem decidiu:** operador.
- **Contexto:** a issue #21 pede o par da casa: o inventário das dependências, o inventário do que é distribuído e a procedência ligada ao commit, à versão, ao target, ao toolchain e ao digest. A fase com Syft sobre imagem do data-boar não se aplica, porque aqui não há contêiner.
- **Decisão:**
  - `sbom/sbom-application.cdx.json`, pelo `cargo cyclonedx` sobre o `Cargo.lock`;
  - `sbom/sbom-runtime.cdx.json`, do binário: nome, versão, target e features;
  - JSON determinístico, sem timestamp nem serial aleatório;
  - licenças copiadas, nunca inventadas;
  - procedência local como evidência, com `signed_slsa: false`;
  - atestado assinado só com o bundle;
  - os scripts `generate-sbom`, `check-sbom` e `emit-provenance` vêm antes do CI;
  - a tabela de estados de falha.
- **Emenda de 2026-12-07 (P4):** o binário publicado é o compilado com `--features candle` (ADR-0006). Por isso, o SBOM de runtime registra o conjunto de features `candle`, e não o padrão. Os pesos continuam fora dos dois SBOMs. O build padrão não é distribuído e não tem SBOM de runtime. O texto dos itens 1 a 8 não mudou.
- **Consequências:** o SBOM das dependências acompanha o `Cargo.lock`; o de runtime muda com a versão, o target ou as features; o atestado assinado só existe com o job OIDC do release (M2.4). As tarefas são M2.2 a M2.5 (#37 a #40).

### ADR-0004: Teste de aceitação pendente em Rust
- **Data:** 2026-12-07 · **Status:** Proposed · **Quem decidiu:** arquiteto-senior (tarefa F0.4, #48); falta a ratificação do operador.
- **Contexto:** os testes de aceitação do QA entram antes da implementação, e o Rust não tem `xfail(strict=True)`. O `#[ignore]` não reprova quando o teste passa.
- **Decisão:**
  - `#[should_panic(expected = "PENDENTE[<ID>]")]` no teste;
  - a parte "então", só com asserts, dentro de `pendente("<ID>", || …)` (`tests/comum/mod.rs`);
  - a preparação fica fora;
  - `pesos_ou_pendente` para os testes que precisam dos pesos;
  - `#[ignore]` proibido nos testes de aceitação.
- **Consequências:** uma marca esquecida, uma preparação que falha e um ID trocado reprovam a execução. A premissa foi testada com o rustc 1.100.1, em debug e em release, com e sem os pesos. A regra "só asserts dentro do `pendente`" depende da revisão. O código e as regras estão em `docs/arquitetura.md`.

### ADR-0005: Release mínimo disparado por tag
- **Data:** 2026-12-07 · **Status:** Proposed · **Quem decidiu:** arquiteto-senior (desenhos da M1.1 e da M1.2, PR #47; registrado na F0.4, #48); falta a ratificação do operador.
- **Contexto:** a 0.1.0 precisa de um release que gere o binário a partir da tag, com checksums e Actions pinadas por SHA (R2, R4).
- **Decisão:**
  - o workflow publica a Release com o `gh`, sem sobrescrever (DM1.2-a);
  - a lógica fica em `scripts/release/*.sh`, testados no `check-all` (DM1.2-b);
  - o runner `ubuntu-24.04` e o Rust `1.100.1` ficam fixados (DM1.2-c);
  - `vX.Y.Z-rc.N` é pré-versão de teste, nunca Latest (DM1.2-d);
  - a seção do CHANGELOG fica `Unreleased` até o corte, e uma tag final sem data é recusada (DM1.1-a).
- **Consequências:** o workflow só roda em tag; uma publicação parcial se recupera apagando a Release, e não a tag; o `ci.yml` continua no `stable` sem fixar; o binário não foi testado em glibc antiga.

### ADR-0006: O binário publicado é compilado com `--features candle`
- **Data:** 2026-12-07 · **Status:** Accepted · **Quem decidiu:** operador, na resposta à P4: "NADA de MOCK" (DM1.2-e).
- **Contexto:** o ADR-0001 deixou o `mock` como padrão do build para o CI rodar sem os pesos. Antes da primeira Release, a P4 perguntou se o binário publicado seria só `mock`.
- **Decisão:**
  - toda Release publica o binário com `--features candle`;
  - nenhum pacote leva os pesos;
  - o `mock` é ferramenta de teste, não produto;
  - o SBOM de runtime registra as features `candle` (emenda ao ADR-0003).
- **P5 (respondida em 2026-12-07):** sim, o padrão do `--embedder` na CLI passa a ser `candle`, e o mock fica só para os testes (M1.4, #50; ADR-0007).
- **Consequências:** a F0.3 (#46) é pré-requisito da M1.2. No CI, o `candle` só prova que compila, e a paridade com os pesos fica na aceitação e no gate local. O `candle` e o `tokenizers` entram no escopo de cadeia de suprimentos do ADR-0003.

### ADR-0007: O padrão da CLI é o `candle`; o `mock` só roda quando pedido
- **Data:** 2026-12-07 · **Status:** Proposed · **Quem decidiu:** o operador decidiu o item 1 (P5: "esse pode ser mock"). Os itens 2 a 5 são do arquiteto-senior, no desenho da M1.4 (#50), e falta a ratificação do operador.
- **Contexto:** o `--embedder` tinha o padrão `mock`, então a CLI caía num embedder não semântico quando ninguém escolhia. O ADR-0006 deixou a P5 em aberto. Dois chamadores no keen-platypus dependem do comportamento: o `kp-lynx-query` passa `--embedder`, e o `kp-striker` só passa `--db`.
- **Decisão:**
  - o padrão é o `candle`, que falha fechado sem a feature ou sem `--model-dir` (DM1.4-a);
  - a validação fica em `make_embedder`, com `lynx: fatal:` e exit 1, e as mensagens de hoje não mudam (DM1.4-b);
  - `--embedder ""` deixa de ser `mock` (DM1.4-c);
  - toda execução com o `mock` escreve uma linha `lynx: WARN embedder=mock …` no stderr (DM1.4-d);
  - o `mock` continua compilado em todo build, mas só roda com `--embedder mock` (DM1.4-e).
- **Consequências:**
  - o build padrão só roda com `--embedder mock`, e os testes sem os pesos passam a flag explícita;
  - um índice gravado com o `mock` é recusado com `stale_index:embedder_mismatch` numa consulta `candle`;
  - o `kp-striker` deixa de indexar até o keen-platypus se adaptar;
  - o braço `candle` dos testes só roda com `cargo test --features candle`.

### ADR-0008: Registro fechado de modelos, id e hash do modelo no manifesto e nenhuma mistura de modelos no store
- **Data:** 2026-12-08 · **Status:** Proposed · **Quem decidiu:** arquiteto-senior, no desenho da M5.1 (#56); falta a ratificação do operador.
- **Contexto:** o MiniLM-L6 é só inglês e não separa o relevante em pt-BR (#56). Os dois candidatos multilíngues de 384 dim carregam pelo mesmo caminho `BertModel` (testado em 2026-12-08). O pin de pesos era uma constante só, o `candle` gravava hash nulo no manifesto, e o modo index não lia o manifesto, então misturava vetores de modelos diferentes.
- **Decisão:**
  - registro fechado `KNOWN_MODELS`, com o bundle identificado pelo sha256 dos pesos e o tokenizer e o config conferidos contra a mesma linha; bundle desconhecido falha fechado (DM5.1-a);
  - `embed_model` = id do registro e `embed_weights_sha256` = sha dos pesos, sem mudar o schema (DM5.1-b);
  - a suíte de retrieval versionada é a régua de todo modelo novo, com a regra de escolha fixada antes da medição (DM5.1-c);
  - a indexação recusa um DB de outro modelo, sem flag; a consulta mantém o `--allow-stale-index` explícito (DM5.1-d);
  - o id do L6 continua `candle-minilm-l6-v2`, e o manifesto da v0.1.0 (hash nulo) é aceito e ganha o hash na próxima indexação (DM5.1-e);
  - `embed` para documento e `embed_query` para consulta, com prefixos e truncamento por linha do registro (DM5.1-f).
- **Consequências:**
  - trocar de modelo exige um `--db` novo, e o `kp-lynx-query` precisa de tarefa no keen-platypus para passar `--model-dir`;
  - um bundle do L6 com outro `tokenizer.json` ou `config.json` deixa de carregar;
  - os bundles multilíngues têm ~460 MB e levam de 1,5 a 2 s para carregar por processo;
  - modelo novo é mudança de código (linha no registro, fixture de paridade e números da suíte), nunca de configuração.

### ADR-0009: SBOM das dependências: gerador fixado, escopo do `Cargo.lock` inteiro e normalização
- **Data:** 2026-12-18 · **Status:** Accepted em 2026-12-18, com emenda de 2026-12-19 · **Quem decidiu:** operador, no chat, em 2026-12-18, sobre a proposta do arquiteto-senior no desenho da M2.2 (#37). A emenda é do arquiteto-senior, da revisão do PR #63.
- **Contexto:** o ADR-0003 manda gerar o SBOM das dependências com o `cargo-cyclonedx`, determinístico e com os crates opcionais, mas deixa a versão, as flags e a normalização para a fase 2. Sem flag, a ferramenta resolve só as features padrão e o target da máquina; o `bom-ref` da raiz traz o caminho absoluto do clone; e a versão da ferramenta vai dentro do JSON.
- **Decisão:**
  - `cargo-cyclonedx` 0.5.10, JSON, CycloneDX 1.5; o script recusa outra versão (DM2.2-a);
  - `--all-features --target all`: todos os crates que o `Cargo.lock` trava, sem as dependências de desenvolvimento (DM2.2-b);
  - sem `serialNumber` e sem `metadata.timestamp`, caminho absoluto trocado por `file://.`, arrays e chaves em ordem, geração `--locked`, offline e atômica (DM2.2-c);
  - **emenda de 2026-12-19:** o id do pacote raiz muda de forma com o nome da pasta do clone (`#0.1.0` ou `#latent-lynx@0.1.0`); a normalização o tira do `resolve.root` do `cargo metadata` e o troca por `path+file://.#<nome>@<versão>` antes da troca do caminho, e falha se sobrar o caminho; as premissas lidas do fonte foram executadas e valem;
  - validação do schema local, com os schemas 1.5 copiados e o `jsonschema` do Python, só nos testes (DM2.2-d);
  - o `osv-scanner` roda com `--config=osv-scanner.toml` no `check-all.sh` e no CI, porque o scan recursivo lê o SBOM e a exceção da raiz não vale para o `sbom/` (testado com a 2.6.0) (DM2.2-e).
- **Consequências:**
  - mesmo commit, mesmo arquivo em qualquer máquina com a ferramenta fixada; trocar a versão é mudança de desenho;
  - o arquivo lista crates que só outros sistemas usam (`windows-sys`), de propósito;
  - o dev precisa do `cargo-cyclonedx` 0.5.10 e do `jq`; o `check-all.sh` acusa a ferramenta ausente, nunca a aprova; o CI não a instala.

### ADR-0010: SBOM do binário: identidade do executável, versionado sem digest, cópia de release com digest
- **Data:** 2026-12-18 · **Status:** Accepted em 2026-12-18 · **Quem decidiu:** operador, no chat, em 2026-12-18, inclusive a leitura do T2.2, sobre a proposta do arquiteto-senior no desenho da M2.3 (#38).
- **Contexto:** o ADR-0003, item 3, define o SBOM do binário pela identidade, pelo target e pela feature (`candle`, P4) e não versiona o hash; o T2.2 pede que ele aponte o digest do artefato.
- **Decisão:**
  - documento CycloneDX 1.5 feito pelo script com `jq`, sem o `cargo-cyclonedx`: o executável em `metadata.component`, o target e a feature como propriedades, sem componentes nem licenças (DM2.3-a);
  - o arquivo versionado não tem digest; o modo de release escreve o mesmo documento com o SHA-256 do executável `latent-lynx`, não do `.tar.gz` (DM2.3-b);
  - target e feature em constantes do script, conferidas contra o `release.yml` por teste (DM2.3-c).
- **Consequências:**
  - o T2.2 fica com a cópia de release, e o item 3 do ADR-0003 continua valendo para o arquivo versionado;
  - publicar a cópia de release e ligá-la à procedência é da M2.4, que muda a regra da M1.2 de que a Release não tem outro arquivo;
  - outro target publicado exige um SBOM do binário por target e a revisão deste ADR.

### ADR-0011: Indexação atômica e consulta que não escreve
- **Data:** 2026-12-30 · **Status:** Accepted em 2027-01-01 · **Quem decidiu:** operador, no chat, em 2027-01-01, sobre a proposta do Jcode (agente).
- **Contexto:** uma indexação interrompida deixava o índice pela metade ou inutilizado, um erro de leitura passava por fim de arquivo e a consulta criava um banco vazio.
- **Decisão:** uma transação por execução, com um savepoint por registro; erro de leitura é fatal; o fingerprint cobre o índice inteiro; a consulta abre o banco sem criá-lo; manifesto de esquema mais novo é recusado.
- **Consequências:** uma execução interrompida perde o próprio progresso, e o índice anterior fica intacto; duas indexações no mesmo `--db` não se misturam; a RAM cresce com o que a execução grava. O contrato 1.0.0 não muda.

### ADR-0012: `path`/`id` é identificador opaco
- **Data:** 2026-12-30 · **Status:** Accepted em 2027-01-01 · **Quem decidiu:** operador, no chat, em 2027-01-01, sobre a proposta do Jcode (agente).
- **Contexto:** a issue #83 pede validar o `path`, que volta ao consumidor como veio. Recusar `..`, caminho absoluto ou `:` quebraria consumidores reais.
- **Decisão:** no máximo 4096 bytes e nenhum caractere de controle; o resto é aceito e devolvido igual. Quem abre arquivo a partir do `path` confere antes.
- **Consequências:** o risco de path traversal continua do lado do consumidor, agora documentado.

### ADR-0013: Contrato de contexto 2.0.0
- **Data:** 2027-01-01 · **Status:** Accepted em 2027-01-01 · **Quem decidiu:** operador, no chat, em 2027-01-01, sobre a proposta do Jcode (agente) no desenho da M6.1 (#73).
- **Contexto:** a M6 pede recuperação com orçamento, escopo e procedência, sem mudar o `1.0.0` que o keen-platypus lê.
- **Decisão:** contrato novo só por flag; um namespace por índice, dado pelo operador; filtros antes do corte; ordem total por distância, `path` e `chunk_index`; orçamento como limite rígido, em bytes ou em tokens de um perfil fixado; seleção gulosa por rank, sem truncar.
- **Consequências:** busca em dois projetos são duas chamadas; um índice sem namespace precisa ser refeito para servir o `2.0.0`; a varredura exata é mais lenta que o KNN e precisa ser medida; a soma contada não é o tamanho do prompt final.
