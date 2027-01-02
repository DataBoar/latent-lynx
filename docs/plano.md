# Latent Lynx: plano de execução

Origem: `docs/description.md`, com as issues #20, #21, #25 e #26 e os ADRs 0000 a 0003. O entendimento foi aprovado pelo usuário em 2026-12-07.

## Resumo

O Latent Lynx é o retrieval local e air-gapped do ecossistema: lê um JSONL agnóstico à fonte, gera os embeddings (MiniLM pelo `candle`, com os pesos pinados por sha256), guarda num `sqlite-vec` e responde `--query` KNN em JSON. Um índice desatualizado falha fechado. A base técnica já está no `main`: o embedder `candle`, o formato da resposta e o manifest (PRs #22 e #27), o `CHANGELOG.md`, a `LICENSE` proprietária e o ADR-0003 proposto.

O plano tem 4 entregas, nesta ordem:

1. **M1, versão 0.1.0:** fecha e publica a versão com o escopo honesto: conferência do que é afirmado, release CI mínimo, tag assinada e GitHub Release.
2. **M2, SBOMs e procedência:** aceita o ADR-0003 e entrega dois SBOMs CycloneDX determinísticos e a procedência do build, com um gate local de atualização.
3. **M3, ingest do finding-set e digest Tortoise:** o contrato finding-set→JSONL e a emissão do handshake-digest do SDK para o selo.
4. **M4, avaliação do Squirrel:** um spike que termina num relatório e numa decisão, sem acoplamento.

A M2 e a M3 podem andar em paralelo depois da M1. A M4 vem depois da M3.

## Requisitos

| ID | Requisito | Tipo | Módulo |
|---|---|---|---|
| R1 | O README e o CHANGELOG descrevem só o que o código entrega: retrieve-only, embedder padrão `mock` não semântico, pesos fora do git, paridade medida em 1 canário e benchmark de smoke | Não funcional | M1 |
| R2 | A versão do `Cargo.toml`/`Cargo.lock` é igual à tag publicada | Funcional | M1 |
| R3 | Release com tag `v0.1.0` assinada e GitHub Release com o binário compilado com `--features candle` (busca semântica real, pesos fora do binário) e os checksums *(revisado por P4)* | Funcional | M1 |
| R4 | Um release CI mínimo gera o binário a partir da tag, com as Actions pinadas por SHA | Não funcional | M1 |
| R5 | O build padrão (sem `candle`) e o CI ficam verdes sem os pesos do modelo | Não funcional | M1, M3 |
| R6 | Um SBOM CycloneDX das dependências Cargo resolvidas e determinístico (mesmo commit, mesmo arquivo) | Funcional | M2 |
| R7 | Um segundo SBOM CycloneDX do binário distribuído, com a adaptação "sem contêiner" documentada | Funcional | M2 |
| R8 | A procedência do build fica ligada ao commit, à versão, ao target, ao toolchain e ao digest do artefato; atestado assinado só quando houver evidência | Não funcional | M2 |
| R9 | O gate local acusa SBOM desatualizado | Não funcional | M2 |
| R10 | O Lynx ingere o finding-set em JSONL pelo contrato alinhado com o keen-platypus#321 | Funcional | M3 |
| R11 | Registro fora do contrato é rejeitado com erro claro, sem panic, e o limite de tamanho por registro (CWE-400) é mantido | Não funcional | M3 |
| R12 | O Lynx emite o handshake-digest do SDK (64-hex) que o Tortoise usa para selar a anotação, determinístico para a mesma entrada | Funcional | M3 |
| R13 | Toda feature nova tem o seu `docs/PLAN_*.md` | Não funcional | M3, M4 |
| R15 | O scan de dependências (OSV) fica verde sem ignorar avisos com correção disponível | Não funcional | F0 |
| R14 | Relatório da avaliação do Squirrel com a medição do KNN sobre locators, o modelo de ameaça para locators com formato de PII e a recomendação sobre índice por tipo de corpus | Funcional | M4 |

## Timeline de tarefas

### F0: fundação do fluxo
- **F0.1** `docs/operacao.md` com o modo do projeto e a proteção do `main` conferida. *(gestão)*
- **F0.2** Atualizar as dependências com aviso do OSV (`zip` 8.6.0→9.x, `libsqlite3-sys`, `serde_json`, `rustix`) até o OSV ficar verde sem afrouxar o `osv-scanner.toml`. *(R15; aberta pelo PM em 2026-12-07: o OSV falhou no PR #30 por avisos novos sobre o `Cargo.lock` do `main`)*
- **F0.3** Corrigir `tests/quati_candle_e2e.rs` (API antiga do `store::upsert`/`QueryHitRow`) e compilar a feature `candle` no gate. *(R5; encontrada pelo backend-dev-senior no PR #45)*
- **F0.4** Base da arquitetura (`docs/arquitetura.md`, `docs/decisoes.md`), com a marca de teste de aceitação pendente em Rust. *(pedida pelo arquiteto-senior no PR #47)*
- **F0.5** `paths-ignore` de docs no CI e correção do comentário do `check-all`. *(trilha rápida; pedida pelo arquiteto-senior no PR #47)*

### M1: versão 0.1.0 (issue #26)
- **M1.1** Conferir o README e o CHANGELOG contra o código; ajustar a seção "v0.1 scope" e as 4 ressalvas. *(R1)*
- **M1.2** Release CI mínimo: workflow na tag que gera o binário e os checksums, com Actions pinadas por SHA. *(R4, R5)*
- **M1.3** *(depende de F0.2 e F0.3)* Conferir a versão no `Cargo.toml`/`Cargo.lock`, gate local verde (`scripts/check-all.sh` com `LYNX_MODEL_DIR`), tag `v0.1.0` assinada e GitHub Release (builder). *(R2, R3; depende de M1.1 e M1.2; depende de P1)*

- **M1.4** Embedder padrão da CLI passa a ser `candle` (o `mock` fica só para testes, atrás de opção explícita), com mensagem clara quando faltar `--model-dir`. *(R3; depende de F0.3; depende de P5; pedida pelo arquiteto-senior no PR #47)*
- M1.3 passa a depender também de M1.4.

### M5: embedder multilíngue para pt-BR (issue #56) — prioridade antes da M2
*Ordem do operador em 2026-12-08: a M5 vem antes da M2 (SBOMs), que espera. Um PR épico só, com a memória do PM dentro.*
- **M5.1** Suíte de retrieval (pt-BR e en, recall@k e MRR) com o baseline do MiniLM-L6; candidato multilíngue de 384 dim (`paraphrase-multilingual-MiniLM-L12-v2` ou `multilingual-e5-small`) carregado pelo `candle`; id e hash do modelo gravados no DB, falha fechada em `--query` com outro modelo; README e `models/README.md` atualizados. *(issue #56)*

- **M5.2** Investigar a q021 da suíte de retrieval (e5-small em 6º), sem mudar a régua congelada da M5.1. *(issue #60; não trava a M5.1)*
  Diagnóstico em 2027-01-02: defeito da suíte, não do modelo. O alvo tem uma tradução no corpus, que ficou em 1º e conta como erro.
- **M5.3** Suíte de retrieval versão 2, no lugar da v1. Desenho em `docs/desenho/M5.3.md`. *(issue #88; destrava a #76)*
  Medida em 2027-01-02: nenhum candidato passou na regra. O README não recomenda modelo para pt-BR e mostra a tabela.

### M2: SBOMs e procedência (issue #21)
- **M2.1** Aceitar o ADR-0003 (decisão do usuário). *(depende de P2)*
- **M2.2** Gerar o SBOM das dependências Cargo, determinístico. *(R6)*
- **M2.3** Gerar o SBOM do binário, com a adaptação sem contêiner documentada. *(R7)*
- **M2.4** Procedência e atestado no release CI, com os estados de verificação e de falha documentados. *(R8; depende de M1.2)*
- **M2.5** Gate de atualização dos SBOMs no `scripts/check-all.sh`. *(R9)*
- **M2.7** Corrigir os greps do A2.3-4 em `scripts/sbom/aceitacao.sh`: `contêiner` sob `LC_ALL=C` e `atest` dentro de `latest`. *(issue #66; antes de liberar a M2.3)*
- **M2.8** Sugestões em aberto das revisões do SBOM das dependências Cargo (PRs #63, #65 e #67). *(issue #68)*

### Épico de robustez (2026-12-30, antes da M6)
*Pedido do operador no chat: juntar numa PR só o que havia de mais grave em qualidade, confiabilidade, segurança e SDKs.*
- `--query` com o prefixo certo do e5 (B1 do PR #61); indexação atômica e consulta que não escreve (ADR-0011); limites de `path`/`id` (#83; ADR-0012); `rusqlite` 0.44.
- **M1.5** Aceitação da M1.1 mais forte e testes de `check_index_fresh`. *(issue #59)*
- **M2.5** e **M2.8**, na lista da M2, e o B1 do PR #70 (SBOM de release sem digest).
- A sequência com os consumidores está em `docs/PLAN_BESTIAIS_INTEGRATION.md`. Pe, Pf e a premissa do selo da M3.3 continuam com o operador.

### M6: recuperação contextual sob orçamento (issue #72)
*Plano em `docs/PLAN_CONTEXT_RETRIEVAL_BUDGET.md`. ADR-0013 aceito em 2027-01-01.*
- **M6.1** Contrato 2.0.0, plano, ADR-0013 e exemplos conferidos por teste. *(issue #73)*
- **M6.3** Namespace, filtros, procedência e esquema 2 do índice. *(issue #75; depende de M6.1)*
- **M6.2** Orçamento e seleção em bytes; falta a contagem em tokens. *(issue #74; depende da M6.3)*
- **Pg (M6.2):** qual é o primeiro tokenizer-alvo? **Resposta:** nenhum por ora; o orçamento fica em bytes (operador, no chat, 2027-01-02). Retomar quando a TSP#61 escolher o primeiro harness e o modelo.

### M3: ingest do finding-set e digest Tortoise (issue #25)
- **M3.1** `docs/PLAN_FINDING_SET_INGEST.md` e o desenho do contrato finding-set→JSONL, alinhado com o KP#321 e com o reaproveitamento do `ConvertTo-LynxJsonl.ps1`. *(R10, R13; depende de P3)*
- **M3.2** Ingest do finding-set pelo contrato, com a rejeição de registros fora dele. *(R10, R11, R5; depende de P3)*
- **M3.3** Emissão do handshake-digest do SDK para o selo Tortoise. *(R12)*

### M4: avaliação do Squirrel (issue #20)
- **M4.1** Spike: medir o KNN sobre locators, levantar o modelo de ameaça dos locators com formato de PII e decidir sobre o índice por tipo de corpus; entrega em `docs/PLAN_SQUIRREL_CONSUMER_EVAL.md`. *(R13, R14)*

## Testes por módulo

### F0
| ID | Teste | Resultado esperado | Requisito |
|---|---|---|---|
| T0.1 | Rodar o OSV no `main` depois da F0.2 | Sem aviso com correção disponível; build e testes verdes | R15 |

### M1
| ID | Teste | Resultado esperado | Requisito |
|---|---|---|---|
| T1.1 | Comparar cada afirmação do README e do CHANGELOG com o comportamento do binário (`--query`, embedder padrão) | Nenhuma afirmação sem comportamento correspondente; as 4 ressalvas presentes | R1 |
| T1.2 | `cargo build` sem features e sem `models/` | Build e testes verdes | R5 |
| T1.3 | Disparar o release CI numa tag de teste | Binário e checksums gerados; Actions referenciadas por SHA | R4 |
| T1.4 | `git tag -v v0.1.0` e comparar com a versão do `Cargo.toml` | Assinatura válida; as versões coincidem | R2, R3 |
| T1.5 | Baixar o binário da Release e conferir o checksum | O checksum confere | R3 |

### M2
| ID | Teste | Resultado esperado | Requisito |
|---|---|---|---|
| T2.1 | Gerar o SBOM Cargo duas vezes no mesmo commit | Arquivos idênticos byte a byte | R6 |
| T2.2 | Validar os dois SBOMs contra o schema CycloneDX | Válidos; o do binário aponta o digest do artefato | R6, R7 |
| T2.3 | Verificar a procedência de um artefato da release | Commit, versão, target e digest batem; um artefato alterado falha | R8 |
| T2.4 | Mudar uma dependência e rodar o gate sem regenerar o SBOM | O gate falha apontando o SBOM desatualizado | R9 |

### M3
| ID | Teste | Resultado esperado | Requisito |
|---|---|---|---|
| T3.1 | Ingerir um finding-set de exemplo do contrato | Todos os registros indexados; `--query` devolve o achado esperado | R10 |
| T3.2 | Ingerir um registro com campo faltando ou de tipo errado | Erro claro com a linha; sem panic; os outros registros não se perdem nem se corrompem | R11 |
| T3.3 | Ingerir um registro acima do limite de tamanho | Rejeitado pelo limite (CWE-400) | R11 |
| T3.4 | Gerar o digest duas vezes da mesma entrada e uma de entrada alterada | Iguais nas duas primeiras (64-hex); diferente na alterada | R12 |
| T3.5 | CI sem os pesos com a feature do ingest | Verde | R5 |

### M4
| ID | Teste | Resultado esperado | Requisito |
|---|---|---|---|
| T4.1 | Revisar o relatório do spike | Tem a medição sobre locators, o modelo de ameaça e uma recomendação clara | R14 |

## Perguntas

Neste projeto, o "cliente" é o próprio operador (usuário).

### Respondidas
- **P2:** O ADR-0003 é aceito? **Resposta:** aceito (usuário, no chat, 2026-12-07). *Revisados: M2.1 vira só registrar a aceitação no ADR; M2.2-M2.5 sem `depende-do-cliente`.*
- **P4:** O binário sai só `mock`? **Resposta:** não; "NADA de MOCK": publicar o binário real com `--features candle` (usuário, no chat, 2026-12-07). *Revisados: R3, M1.2 (o release CI compila e testa com `candle`), M1.3, M2.3 (o SBOM do binário cobre o `candle`), T1.3 e T1.5 (o binário da Release responde busca semântica com os pesos), M1.1 (o README não pode dizer que o binário publicado é só `mock`). F0.3 vira pré-requisito do M1.2.*

- **P3:** O formato do finding-set ainda muda? **Resposta:** o usuário não sabia; o PM conferiu em 2026-12-07: o KP#321 (finding-set unificado e export pro Lynx) está aberto, sem PR nem milestone, mas o registro `kp-finding.v1` já existe no main do KP (`schemas/kp-finding.v1.schema.json`), com planos ligados (`PLAN_SECURITY_AUDIT_SKILL_LYNX_INTEGRATION.md`, `PLAN_KP_SHARED_FINDINGS_SARIF_GRC.md`, `DECISION_52-lynx-retrieval-history.md`). *Revisados: M3.1 desenha o ingest sobre registros `kp-finding.v1` em JSONL (o schema por registro), sem esperar o finding-set unificado; M3.2 fica bloqueada só se o schema mudar.*
- **P5:** O padrão da CLI deixa de ser `mock`? **Resposta:** sim; o mock fica só para os testes ("esse pode ser mock", usuário, no chat, 2026-12-07). *Revisados: M1.4 confirmada (padrão `candle`, mock só por `--embedder mock` nos testes), M1.1 (texto do README).*

### Em aberto
- **P1:** O corte da 0.1.0 espera o `kp-lynx-query` estar no contrato 1.0.0? **Suposição:** não; a nota de lançamento registra isso como dependência do consumidor. *Dependem: M1.3, R3.*
- **Pa (M5.1):** a suíte de retrieval pode usar as notas reais do operador? **Resposta:** sim ("Claro q pode usar minhas notas reais", pelo usuário, no chat, 2026-12-08), **restringida pela Pc**.
- **Pc (M5.1):** de onde vêm as notas da 2ª fatia? **Resposta:** NÃO usar notas privadas do operador (vault ou memória): o repo é público e a suíte vai junto. A 2ª fatia usa texto pt-BR já público (ex.: os `*.pt_BR.md` de DataBoar/data-boar e FabioLeitao/hitl-review-graph), com atribuição e licença conferidas, ou texto sintético escrito para a suíte (pelo usuário, via Owl, 2026-12-08). *Revisados: M5.1 (2ª fatia versionável, sem variável de caminho privado; a regra de escolha não muda).*
- **Pb (M5.1):** limiares da regra de escolha. **Suposição:** +0,10 de MRR em pt-BR e no máximo −0,05 em inglês; mudam só antes da medição.
- **Pd (M5.1):** nenhum candidato passou na regra de escolha (e5-small reprovado só pela q021 em 6º). **Resposta:** opção 1: fechar a M5.1 sem trocar o modelo padrão; e5 disponível por `--model-dir`; o README diz com clareza "para pt-BR, use o e5", com a tabela medida (pt-pt, en-pt, en-en, RAM), sem chamar de exceção e sem mudar a regra depois da medição; investigar a q021 na M5.2 (#60). Antes do PR, `lint-here` com saída 0 sem afrouxar a regra; registrar como lacuna conhecida o truncamento acima de 128/512 tokens e o pooling não conferidos contra o `modules.json` oficial (pelo usuário, via Owl, 2026-12-08). *Revisados: M5.1 (passos 6 e 7), M5.2 criada.* **Substituída em 2027-01-02** pela regra da M5.3: sem candidato aprovado na suíte v2, o README não recomenda modelo.
- **Pe (M5.1):** o parecer cego de fb8c466 (PR #61) mostrou que as consultas marcadas `issue-56` (q001, q021, q022, q023) não são as 4 da #56 e que o corpus não cumpre a regra de paráfrase. A medição e a decisão Pd partem disso. **Resposta:** suíte versão 2 (operador, no chat, 2027-01-02), desenhada na M5.3 (#88). *Dependem: M5.1 (PR #61), M5.2 (#60), Pd.*
- **Pf (M5.1):** 16 textos do corpus citam o T14, máquina, chaves e backup, num repo que pode virar público. **Resolvida na M5.3:** os textos eram ficção de um agente com nomes de máquinas reais, e saíram com a troca dos arquivos. O histórico não foi reescrito.
