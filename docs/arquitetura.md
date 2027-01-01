# Arquitetura do Latent Lynx

Base técnica que todo desenho (`docs/desenho/<ID>.md`) e todo código do repositório seguem. As decisões que a sustentam estão em [`docs/decisoes.md`](decisoes.md). Este documento descreve o que existe no `main` em 2026-12-07. Onde ele cria uma regra nova, cita o ADR que a registra.

## Visão

O Latent Lynx é **um binário de linha de comando**, `latent-lynx`, de um único crate Rust na raiz do repositório (ADR-0000, ADR-0001). Não tem servidor, API HTTP, tela, banco remoto nem contêiner. Ele roda offline (air-gapped) e não baixa nada.

Tem dois modos, escolhidos pela presença de `--query`:

| Modo | Entrada | Saída |
|---|---|---|
| **index** (sem `--query`) | JSONL por `--input <arquivo>` ou pelo stdin | grava os vetores e o manifesto do índice no SQLite (`--db`); o resumo vai para o stderr |
| **query** (`--query <texto>`) | o índice em `--db` | um único objeto JSON (o envelope `lynx_query_hits`, `contract_version` `1.0.0`) no stdout |

Os serviços externos são só arquivos locais:
- os pesos do MiniLM em `--model-dir` (feature `candle`), conferidos por sha256 (`models/README.md`);
- o JSONL de origem (Quirky Quati ou o finding-set do keen-platypus, M3).

O consumidor do `--query` é o `kp-lynx-query` (keen-platypus). O contrato dele está em [`docs/ops/QUERY_AND_INDEX_MANIFEST.md`](ops/QUERY_AND_INDEX_MANIFEST.md) e na tabela "Contrato `--query`" do README.

### Artefato publicado

A Release publica só o binário compilado com `--features candle`, que faz busca semântica real (ADR-0006, resposta do operador à P4: "NADA de MOCK"). Os pesos nunca entram no binário nem na Release. O build padrão, sem `candle`, continua existindo para o CI e para os testes que não precisam dos pesos (R5).

## Módulos e dependências

| Módulo | Responsabilidade | Pode usar |
|---|---|---|
| `src/main.rs` | CLI (`clap`): argumentos, escolha do modo, stdout, stderr e código de saída do processo | todos os módulos da biblioteca |
| `src/input.rs` | ler o JSONL linha a linha com limite de tamanho por registro (`MAX_RECORD_BYTES`, CWE-400) e de `path`/`id` (ADR-0012), aceitar ou pular cada linha; constante `EMBEDDING_DIM` | `quati` |
| `src/quati.rs` | adaptador das linhas do Quirky Quati (`excerptStatus == EXCERPT_OK`) | `input` (tipos `AcceptedRecord`, `LineOutcome`) |
| `src/embed.rs` | trait `Embedder` (`embed` para documento, `embed_query` para consulta), `MockEmbedder` determinístico, o registro fechado de modelos (`KNOWN_MODELS`, ADR-0008) e a carga pelo `candle` (atrás da feature) | `input::EMBEDDING_DIM` |
| `src/store.rs` | SQLite + `sqlite-vec`: esquema, migração, `upsert`, abertura sem criar o arquivo para a consulta (ADR-0011), manifesto do índice, recusa de índice desatualizado na consulta e de outro modelo na indexação (ADR-0008), KNN | `input::EMBEDDING_DIM` |
| `src/lib.rs` | só expõe os módulos para os testes de integração | |

Propostos no desenho da M6.1 (ADR-0013, proposto), ainda sem código:

| Módulo | Responsabilidade | Pode usar |
|---|---|---|
| `src/context.rs` (#75) | montar o envelope `lynx_context_hits` 2.0.0; não abre o banco | tipos de `store` e de `budget` |
| `src/budget.rs` (#74) | contagem por perfil fixado e seleção sob limite; função pura sobre custos | nenhum módulo interno |

Regras:
- **`main.rs` é o único que decide o código de saída** e o único que escreve no stdout. O stdout no modo query é só o envelope JSON. Nenhum log vai para o stdout.
- A biblioteca devolve `Result<_, String>`. Ela pode avisar no stderr com o prefixo `lynx:` (como `input` faz nos `skip` e `store` no `WARN stale_index`), mas nunca encerra o processo (`process::exit`) nem entra em pânico por causa de uma entrada ruim (ADR-0001).
- `store` não conhece `embed` no código de produção: recebe o vetor pronto e o nome do embedder. Só os testes de `store` usam o `MockEmbedder`.
- Uma dependência nova entre módulos, ou um módulo novo, vai no desenho da tarefa, com esta tabela atualizada no mesmo PR.

Pontos frágeis conhecidos, mantidos como estão até uma tarefa tratar deles:
- `input` e `quati` dependem um do outro (ciclo de tipos). Uma tarefa que mexa nos dois (M3.2, por exemplo) deve mover os tipos compartilhados para um lugar só, e não aprofundar o ciclo.
- Os erros são `String`. Os consumidores e os testes conferem o texto (`stale_index:`, `missing_index_manifest`, `lynx: fatal:`), então esse texto é contrato: mudá-lo é mudança de contrato e vai no desenho.

## Frontend

Não se aplica: o projeto não tem tela. A saída para pessoas é o stderr e a documentação. Se um dia houver tela, a área `ux` e esta seção entram por um ADR.

## Convenções

- **Código:** Rust 2021, `cargo fmt` e `cargo clippy -D warnings` limpos. O lint `missing_transmute_annotations` é `deny` no `Cargo.toml` (FFI do `sqlite-vec`).
- **Nomes:** o código e as mensagens do binário em inglês. Os documentos do time (`docs/arquitetura.md`, `docs/decisoes.md`, `docs/desenho/`, `docs/plano.md`) em português. Os ADRs em `docs/adr/` em inglês, a partir do ADR-0002 (o 0000 e o 0001 ficam em português, como foram escritos).
- **Mensagens e saída:** toda linha do binário no stderr começa com `lynx:`. Os erros fatais são `lynx: fatal: <motivo>`. Os códigos de saída são contrato (tabela do README):
  - `0`: sucesso;
  - `1`: erro fatal (argumento inválido, banco, índice desatualizado ou ausente);
  - `2`: nenhum registro aceito;
  - `3`: registros aceitos e nenhum gravado.
  - O `clap` também sai com `2` para um argumento desconhecido.
- **Contratos de dados:** o envelope do `--query` tem `contract_version`. Uma mudança que quebra o consumidor sobe a versão maior e é combinada com o keen-platypus antes. O manifesto do índice (`index_manifest`) decide se um índice está desatualizado. Mudar o embedder, os pesos ou a estratégia de chunk muda o manifesto, e o índice antigo passa a ser recusado (falha fechado).
- **Identificadores:** os registros são identificados pelo `path` e pela impressão digital sha256 da linha (`store::fingerprint_line`). Nada usa identificador aleatório.
- **Data, hora e fuso:** o binário não lê o relógio, e o índice não guarda data. Uma tarefa que precisar de tempo recebe o instante por parâmetro, em UTC, para o teste fixá-lo.
- **Dinheiro:** não se aplica.
- **Configuração e segredos:** só argumentos da CLI. Não há arquivo de configuração, variável de ambiente lida pelo binário nem segredo. `LYNX_MODEL_DIR` é uma variável **só dos testes e do gate local**, que aponta para os pesos.
- **Rede:** nenhuma. Nenhum download, nem dos pesos. Uma dependência que faça acesso à rede em tempo de execução não entra (ADR-0001).
- **Pesos e artefatos grandes:** fora do git. O `.gitignore` ignora `*.safetensors`, `*.onnx`, `*.gguf` e os bancos (`*.db`, `*.sqlite`, `*.sqlite3`). Só o `models/README.md` é versionado e traz os sha256 que o binário confere. Os outros arquivos de um diretório de modelo (como `tokenizer.json`) não são ignorados por padrão: não entram num commit.
- **Pacotes ignorados:** o `osv-scanner.toml` e o `deny.toml` só ignoram um aviso com motivo e link escritos no próprio arquivo, e nunca um aviso que tem correção disponível (R15).

## Padrões de teste

### Tipos e responsáveis

| Tipo | Onde fica | Quem escreve | O que usa |
|---|---|---|---|
| **Unitário** | `#[cfg(test)] mod tests` no próprio arquivo de `src/` | o dev, no TDD | as funções do módulo |
| **Integração** | `tests/<nome>.rs` | o dev, no TDD | a API da biblioteca (`latent_lynx::…`) ou o binário |
| **Aceitação** | `tests/aceitacao_<ID>.rs` (ex.: `tests/aceitacao_m1_1.rs`) | o QA, antes da implementação, num PR próprio | **só o binário** (`env!("CARGO_BIN_EXE_latent-lynx")`), como caixa-preta: argumentos, stdin, stdout, stderr, código de saída e os arquivos que ele grava |
| **Workflow e scripts** | `scripts/<área>/test.sh` | o dev | o script com entradas fixas em `mktemp -d` |

Um teste que precisa dos pesos declara `required-features = ["candle"]` no `Cargo.toml` (se o arquivo inteiro precisa da feature) e lê `LYNX_MODEL_DIR`.

### Fixtures e dados

- Fixtures pequenas e versionadas: `fixtures/` (as de exemplo, que o README também usa) e `tests/fixtures/<teste>/` (as de um teste só).
- O banco de cada teste é um arquivo num `tempfile::TempDir` ou `NamedTempFile`, apagado no fim. Nenhum teste usa o banco de outro nem um caminho fixo fora do diretório temporário.
- Dados gerados no próprio teste, como em `src/store.rs`. Não há biblioteca de fábricas.

### O que pode e o que não pode ser simulado

- **Pode:** o embedder, com o `MockEmbedder`, nos testes que não tratam da qualidade semântica. Ele é determinístico (sha256 do texto) e é o motivo de o CI rodar sem os pesos.
- **Não pode:** o SQLite e o `sqlite-vec` (sempre os reais, num arquivo temporário); o binário nos testes de aceitação (sempre o compilado pelo `cargo`); os pesos num teste que afirma busca semântica ou paridade (sempre os reais, por `LYNX_MODEL_DIR`).
- O `mock` é ferramenta de teste e não é produto. Nada publicado depende dele (ADR-0006).

### Determinismo

- **Relógio:** o código não lê o relógio. Os scripts de teste usam datas literais.
- **Aleatoriedade:** nenhuma. Os vetores do `mock` são sha256, e os do `candle` são determinísticos na mesma máquina, conferidos por tolerância (`tests/fixtures/minilm_parity/parity_ref.json`).
- **Rede:** nenhuma, nem nos testes. Os testes de scripts de release não chamam `git` nem a rede.
- **Isolamento:** um diretório temporário por teste, o que permite a execução paralela do `cargo test` e não depende da ordem.
- **Pesos:** um teste que precisa dos pesos e não os encontra **não pode passar em silêncio como verificado**. Hoje, `tests/minilm_parity.rs` e `tests/quati_candle_e2e.rs` imprimem `skip …` no stderr e retornam, e o `cargo test` os conta como passados. Isso é um ponto frágil conhecido, e a tarefa de torná-lo visível foi pedida ao project-manager junto com a entrega desta base. Até ela existir, a evidência de paridade vale só no gate local com `LYNX_MODEL_DIR` (M1.3) e na aceitação com os pesos.

### Testes de aceitação e a marca de pendente

O Rust não tem `xfail(strict=True)`. A marca equivalente deste projeto (ADR-0004) usa o `#[should_panic(expected = …)]` do próprio `cargo test` e uma função auxiliar, `pendente`, em `tests/comum/mod.rs`. Ela tem o mesmo rigor do xfail estrito:

| Situação | Resultado no `cargo test` |
|---|---|
| A verificação falha (comportamento ainda não implementado) | `ok`: falha esperada |
| A verificação passa com a marca ainda no teste | **FAILED**: `test did not panic as expected` e, no stderr, `PENDENTE[<ID>] PASSOU: …` |
| A preparação falha (fixture ausente, binário que não roda, diretório temporário) | **FAILED**: `panic did not contain expected string` |
| O ID do atributo diverge do ID da chamada (por exemplo, `A1.4-1` contra `A1.4-10`) | **FAILED**: o `]` do marcador impede que um ID seja prefixo de outro |

**Premissa testada** em 2026-12-07, num crate avulso no scratchpad com o rustc 1.100.1 (a toolchain local e a fixada no release da M1.2), em `cargo test --no-fail-fast` (debug) e `cargo test --no-fail-fast --release`, com e sem `LYNX_MODEL_DIR`, e de novo com `panic = "abort"` nos perfis `dev` e `release`. Os 4 casos da tabela, os 2 casos dos pesos e os testes DB-1 a DB-4, abaixo, deram o resultado esperado em todas as combinações. O `cargo clippy --all-targets -- -D warnings` e o `rustfmt --check` ficaram limpos no código abaixo. O projeto não tem contêiner, então este é o ambiente de teste das premissas.

**O código da marca.** Quem cria o arquivo é o QA, no primeiro PR de aceitação que tiver um teste pendente. O conteúdo é exatamente este:

```rust
// tests/comum/mod.rs: marca de teste de aceitação pendente (ADR-0004).
#![allow(dead_code)]

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;

/// Roda a parte "então" de um teste pendente. Se ela falha, reemite a falha
/// com o marcador `PENDENTE[<id>]`, que o `#[should_panic(expected = …)]` do
/// teste espera. Se ela passa, retorna normalmente, e o `cargo test` reprova o
/// teste por não ter falhado: é hora de tirar a marca.
pub fn pendente<F: FnOnce()>(id: &str, entao: F) {
    match catch_unwind(AssertUnwindSafe(entao)) {
        Err(p) => {
            let msg = p
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            panic!("PENDENTE[{id}]: {msg}");
        }
        Ok(()) => {
            eprintln!("PENDENTE[{id}] PASSOU: tire o #[should_panic] e o pendente(...) deste teste")
        }
    }
}

/// Para um teste pendente que precisa dos pesos: sem `LYNX_MODEL_DIR`, o teste
/// conta como pendente e não verificado (aparece no stderr), em vez de passar
/// em silêncio.
pub fn pesos_ou_pendente(id: &str) -> PathBuf {
    escolher_pesos(id, std::env::var("LYNX_MODEL_DIR").ok())
}

/// A decisão de `pesos_ou_pendente`, sem ler o ambiente (para o teste DB-4).
pub fn escolher_pesos(id: &str, valor: Option<String>) -> PathBuf {
    match valor {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => panic!("PENDENTE[{id}]: sem o diretório de pesos (LYNX_MODEL_DIR ou LYNX_MODEL_DIR_ALT, conforme o teste), não verificado"),
    }
}
```

**Como escrever um teste pendente** (exemplo: o A1.4-2 de `docs/desenho/M1.4.md`, simplificado; em caso de diferença, vale o desenho):

```rust
// tests/aceitacao_m1_4.rs
mod comum;
use comum::pendente;
use std::process::Command;

#[test]
#[should_panic(expected = "PENDENTE[A1.4-2]")]
fn a1_4_2_query_sem_embedder_falha_fechado() {
    // dado / quando: FORA do pendente. Uma falha aqui reprova o teste.
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    let out = Command::new(env!("CARGO_BIN_EXE_latent-lynx"))
        .arg("--query")
        .arg("x")
        .arg("--db")
        .arg(&db)
        .output()
        .expect("rodar o binário");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let db_criado = db.exists(); // I/O de coleta: fora do pendente
    let falta = if cfg!(feature = "candle") { "--model-dir" } else { "--features candle" };
    // então: DENTRO do pendente, só asserts sobre o que já foi coletado.
    pendente("A1.4-2", || {
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert!(!db_criado);
        assert!(stderr.contains("lynx: fatal: embedder=candle requires"));
        assert!(stderr.contains(falta));
    });
}
```

Regras da marca:
1. **Dado e quando ficam fora do `pendente`:** fixtures, diretórios temporários, a execução do binário e a leitura dos arquivos. **Dentro dele, só asserts** sobre valores já coletados, sem I/O, sem rodar processo e sem `expect`/`unwrap` de preparação. É isso que impede uma falha de preparação de passar como falha esperada. O revisor confere essa regra em todo PR de aceitação.
2. O ID do `expected = "PENDENTE[<ID>]"` e o do `pendente("<ID>", …)` são o mesmo ID `A<tarefa>-<n>` do desenho.
3. Um teste pendente que precisa dos pesos chama `pesos_ou_pendente("<ID>")` na preparação, no lugar da leitura direta de `LYNX_MODEL_DIR`. Sem os pesos, ele conta como pendente não verificado. Com os pesos e o comportamento pronto, ele reprova até a marca sair. O rigor estrito desses testes vale onde há pesos: no gate local da M1.3 e na máquina do operador.
4. **É proibido `#[ignore]`** num teste de aceitação: ele não reprova quando o teste passa. A marca depende de os testes rodarem com *unwind*: o Cargo ignora o `panic` dos perfis nos alvos de teste (testado com `panic = "abort"` em `dev` e `release`, sem mudança no resultado). Não use a opção instável `-Z panic-abort-tests`, que faria o `catch_unwind` deixar de funcionar.
5. **Tirar a marca é do dev**, no PR que implementa a tarefa: ele remove o `#[should_panic]` e troca `pendente("<ID>", || { … })` pelo bloco puro. O PR do dev não pode deixar nenhuma marca do ID da tarefa: `grep -rn 'PENDENTE\[A<tarefa>-' tests/` volta vazio.
6. Para listar o que está pendente no repositório: `grep -rn 'should_panic(expected = "PENDENTE\[' tests/`.

**Junto com o `tests/comum/mod.rs`**, o QA cria `tests/comum_pendente.rs`, com os testes da própria marca:
- **DB-1:** dada uma verificação que falha, quando o teste com `#[should_panic(expected = "PENDENTE[X-1]")]` chama `pendente("X-1", …)`, então ele passa.
- **DB-2:** dada uma verificação que passa, quando chamo `pendente("X-2", || {})` sem `should_panic`, então a função retorna normalmente (é o que faz o `should_panic` reprovar).
- **DB-3:** dada uma verificação que falha, quando chamo `pendente("X-3", …)` dentro de `catch_unwind`, então o texto do pânico começa com `PENDENTE[X-3]: ` e contém a mensagem original.
- **DB-4:** quando chamo `escolher_pesos("X-4", None)` e `escolher_pesos("X-4", Some(String::new()))` dentro de `catch_unwind`, então os dois entram em pânico com `PENDENTE[X-4]`; com `Some("/pesos".into())`, a função devolve `/pesos`. O teste não altera variáveis de ambiente, que são do processo inteiro e afetariam os testes que rodam em paralelo.

### Comandos

- Tudo, como no CI: `cargo test --all-targets --locked`.
- Só a aceitação de uma tarefa: `cargo test --locked --test aceitacao_m1_1`.
- Com a feature `candle` e os pesos: `LYNX_MODEL_DIR=<dir> cargo test --all-targets --locked --features candle`. No `main` de 2026-12-07 esse comando ainda não compila: o `tests/quati_candle_e2e.rs` usa uma API antiga, e a correção é a F0.3 (#46).
- O gate completo, antes de todo push e todo PR: `scripts/check-all.sh`, com saída 0 no SHA exato que sobe (o `CHECK_ALL_EXIT=0` vai no corpo do PR).

## Ferramentas

As que já rodam (`scripts/check-all.sh` e `.github/workflows/`), cada uma com o motivo:

| Ferramenta | Garante | Onde |
|---|---|---|
| `cargo fmt --check` | formatação única | check-all, CI |
| `cargo check` / `cargo test --all-targets --locked` | compila e testa com o `Cargo.lock` exato | check-all, CI |
| `cargo clippy -D warnings` | nenhum aviso de lint; `transmute` sem tipo é erro | check-all, CI |
| `cargo audit` | avisos RUSTSEC nas dependências | check-all, CI |
| `cargo deny` | avisos, licenças, origens e crates duplicados (`deny.toml`) | check-all, CI |
| `osv-scanner` | avisos OSV no `Cargo.lock` | check-all, CI (`osv-scanner.yml`) |
| `gitleaks` | segredo no histórico | check-all |
| `zizmor` | falhas de segurança nos workflows | check-all |
| `semgrep` (`p/rust`, `p/secrets`) | padrões inseguros no código | check-all |
| `cargo-cyclonedx` 0.5.10 (`scripts/generate-sbom.sh`) | inventário CycloneDX das dependências Cargo, determinístico | check-all |
| Actions pinadas por SHA de 40 hex | nenhuma Action muda sem um commit | CI (e o teste D1.2-12 da M1.2) |

Equivalentes das sugeridas para Python, ainda **não adotadas**. Cada uma entra pela tarefa que precisar dela, com o desenho dizendo por quê:
- `proptest` (no lugar do `hypothesis`): candidata para o ingest do finding-set (M3.2, R11), onde há entrada externa arbitrária.
- `cargo-mutants` (no lugar do `mutmut`): à mão, só nos módulos alterados, quando o revisor pedir.
- Guarda das dependências entre módulos (no lugar do `import-linter`): a crate é pequena. A regra da tabela "Módulos e dependências" é conferida na revisão até um teste fazer isso.
- Relógio (`time-machine`), fábricas (`factory_boy`) e ordem aleatória (`pytest-randomly`): não fazem falta. O código não lê o relógio, os dados são gerados no teste, e o `cargo test` já roda em paralelo, sem ordem garantida.

### Toolchain

O release (M1.2) fixa o Rust `1.100.1` e o runner `ubuntu-24.04` (ADR-0005). O `ci.yml` usa o `stable`, sem fixar. Uma divergência entre os dois só aparece no build da tag. Ao subir a toolchain do release, o dev roda de novo o D1.2-1.

## Docker, gancho de commit e CI

- **Docker:** não se aplica. O artefato é um binário, não uma imagem (ADR-0003), e o ambiente de desenvolvimento e de teste é a toolchain Rust local. Não há `scripts/compose.sh`.
- **Gancho de commit:** o repositório não tem gancho próprio. O gate é o `scripts/check-all.sh`, rodado à mão antes do push. Um commit só de documentação não depende de nada além do `git`.
- **CI que não gasta cota à toa:** o `ci.yml` e o `osv-scanner.yml` rodam em todo push no `main`, inclusive nos de documentação. O `paths-ignore: ["docs/**", ".claude/agent-memory/**"]` no gatilho `push` é a tarefa F0.5 (#49). Os PRs rodam sempre o CI completo.
- **Release:** `.github/workflows/release.yml`, disparado só por tag, com a lógica em `scripts/release/*.sh` (desenho da M1.2, ADR-0005).

## TDD no projeto

1. **Commit `test:`** com os testes D da especificação e os esqueletos do contrato. Em Rust, o esqueleto de uma função é `todo!("<ID do desenho>")`, e a flag nova já existe no `clap`, mas cai no `todo!`. Os testes falham pelo motivo certo (`not yet implemented`), não por erro de compilação. Nos scripts, o esqueleto sai com 1 e `not implemented`.
2. **Commits `feat:` e `fix:`** até os testes passarem.
3. **Commit `refactor:`**, se houver.
4. Os testes de aceitação do QA entram antes, num PR próprio, com a marca de pendente. O dev tira a marca no PR dele, ao implementar.
5. O que não cabe no TDD clássico (workflow, scripts de release) é testado como o desenho mandar: scripts com testes em shell e entradas fixas, e workflows com `actionlint` e `zizmor`.

## Política de merge

Sempre merge commit (`gh pr merge --merge`, pelo `merge-green` do PM no modo autônomo), nunca squash, para não apagar a ordem dos commits que mostra o TDD. O `main` exige PR e commit assinado (`docs/operacao.md`).

## Decisões

O índice está em [`docs/decisoes.md`](decisoes.md), e o texto de cada uma em `docs/adr/`.
