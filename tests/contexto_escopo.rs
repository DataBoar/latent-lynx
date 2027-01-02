//! Contrato de contexto `2.0.0` pela CLI: namespace, filtros, ordem e orçamento (#75, #74).
//! Cada teste cita a tabela de `docs/desenho/M6.1.md` que confere.

mod contrato_comum;

use contrato_comum::valida;
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

struct Indice {
    _dir: TempDir,
    db: PathBuf,
}

impl Indice {
    fn novo() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = dir.path().join("lynx.db");
        Self { _dir: dir, db }
    }

    fn com(ns: &str, registros: &[Value]) -> Self {
        let i = Self::novo();
        let out = i.indexa(&["--namespace", ns], registros);
        assert_eq!(out.status.code(), Some(0), "{}", erro(&out));
        i
    }

    fn roda(&self, args: &[&str], entrada: &str) -> Output {
        let mut p = Command::new(env!("CARGO_BIN_EXE_latent-lynx"))
            .args(["--embedder", "mock", "--db"])
            .arg(&self.db)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("rodar o binário");
        // O processo pode recusar os argumentos e sair antes de ler o stdin.
        let _ = p.stdin.take().expect("stdin").write_all(entrada.as_bytes());
        p.wait_with_output().expect("esperar")
    }

    fn indexa(&self, args: &[&str], registros: &[Value]) -> Output {
        let linhas: String = registros.iter().map(|r| format!("{r}\n")).collect();
        self.roda(args, &linhas)
    }

    fn consulta(&self, ns: &str, texto: &str, extra: &[&str]) -> Output {
        let mut args = vec!["--query", texto, "--contract", "2.0.0", "--namespace", ns];
        args.extend(extra);
        self.roda(&args, "")
    }

    /// Consulta que tem de dar certo e passar no validador do contrato.
    fn envelope(&self, ns: &str, texto: &str, extra: &[&str]) -> Value {
        let out = self.consulta(ns, texto, extra);
        assert_eq!(out.status.code(), Some(0), "{}", erro(&out));
        let saida = String::from_utf8(out.stdout).expect("UTF-8");
        assert_eq!(valida(&saida), Ok(()), "{saida}");
        serde_json::from_str(&saida).expect("json")
    }

    fn sql(&self, comandos: &str) {
        latent_lynx::store::open(&self.db)
            .expect("abrir")
            .execute_batch(comandos)
            .expect("sql");
    }
}

fn erro(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn recusa(out: &Output, mensagem: &str) {
    assert_eq!(out.status.code(), Some(1), "{}", erro(out));
    assert!(out.stdout.is_empty(), "stdout deveria estar vazio");
    let esperado = format!("lynx: fatal: {mensagem}");
    assert!(
        erro(out).lines().any(|l| l.starts_with(&esperado)),
        "sem '{esperado}' em: {}",
        erro(out)
    );
}

fn reg(path: &str, excerpt: &str) -> Value {
    json!({"path": path, "excerpt": excerpt})
}

fn rotulado(path: &str, corpus: &str, source: &str) -> Value {
    json!({"path": path, "excerpt": format!("texto de {path}"), "corpus": corpus, "source": source})
}

fn ids(e: &Value) -> Vec<&str> {
    let hits = e["hits"].as_array().expect("hits");
    hits.iter().map(|h| h["id"].as_str().expect("id")).collect()
}

#[test]
fn projetos_com_textos_iguais_nao_cruzam() {
    let a = Indice::com("a", &[reg("x.md", "mesmo texto")]);
    let b = Indice::com("b", &[reg("y.md", "mesmo texto")]);
    assert_eq!(ids(&a.envelope("a", "mesmo texto", &[])), ["x.md"]);
    assert_eq!(ids(&b.envelope("b", "mesmo texto", &[])), ["y.md"]);
    recusa(
        &a.consulta("b", "mesmo texto", &[]),
        "index_namespace_mismatch: index=a run=b",
    );
}

#[test]
fn indexar_com_outro_namespace_e_recusado_sem_mudar_o_indice() {
    let i = Indice::com("a", &[reg("x.md", "um")]);
    let antes = std::fs::read(&i.db).expect("ler db");
    recusa(
        &i.indexa(&["--namespace", "b"], &[reg("y.md", "dois")]),
        "index_namespace_mismatch: index=a run=b",
    );
    recusa(
        &i.indexa(&[], &[reg("y.md", "dois")]),
        "index_namespace_mismatch: index=a run=(none)",
    );
    assert_eq!(std::fs::read(&i.db).expect("ler db"), antes);

    let out = i.indexa(&["--namespace", "a"], &[reg("y.md", "dois")]);
    assert_eq!(out.status.code(), Some(0), "{}", erro(&out));
    assert_eq!(ids(&i.envelope("a", "um", &[])).len(), 2);
}

#[test]
fn indice_sem_namespace_serve_so_o_contrato_antigo() {
    let i = Indice::novo();
    assert_eq!(i.indexa(&[], &[reg("x.md", "um")]).status.code(), Some(0));
    assert_eq!(i.roda(&["--query", "um"], "").status.code(), Some(0));
    recusa(&i.consulta("a", "um", &[]), "index_namespace_missing");
    recusa(
        &i.indexa(&["--namespace", "a"], &[reg("y.md", "dois")]),
        "index_namespace_mismatch: index=(none) run=a",
    );
}

fn esquema_1() -> Indice {
    let i = Indice::novo();
    assert_eq!(i.indexa(&[], &[reg("x.md", "um")]).status.code(), Some(0));
    i.sql(
        "ALTER TABLE index_manifest DROP COLUMN namespace;
         ALTER TABLE documents DROP COLUMN corpus;
         ALTER TABLE documents DROP COLUMN source;
         ALTER TABLE documents DROP COLUMN namespace;
         UPDATE index_manifest SET schema_version = 1;",
    );
    i
}

#[test]
fn indexacao_recusada_nao_migra_o_esquema_1() {
    let i = esquema_1();
    let antes = std::fs::read(&i.db).expect("ler db");
    recusa(
        &i.indexa(&["--namespace", "a"], &[reg("y.md", "dois")]),
        "index_namespace_mismatch: index=(none) run=a",
    );
    assert!(std::fs::read(&i.db).expect("ler db") == antes, "db mudou");
}

#[test]
fn indexacoes_simultaneas_migram_o_esquema_1_uma_vez() {
    for _ in 0..10 {
        let i = esquema_1();
        std::thread::scope(|s| {
            let i = &i;
            let runs: Vec<_> = (0..4)
                .map(|n| s.spawn(move || i.indexa(&[], &[reg(&format!("{n}.md"), "dois")])))
                .collect();
            for r in runs {
                let out = r.join().expect("thread");
                assert_eq!(out.status.code(), Some(0), "{}", erro(&out));
            }
        });
    }
}

#[test]
fn indice_do_esquema_1_continua_no_contrato_antigo_e_migra() {
    let i = esquema_1();
    let antes = std::fs::read(&i.db).expect("ler db");
    assert_eq!(i.roda(&["--query", "um"], "").status.code(), Some(0));
    recusa(&i.consulta("a", "um", &[]), "index_namespace_missing");
    assert_eq!(std::fs::read(&i.db).expect("ler db"), antes);

    assert_eq!(i.indexa(&[], &[reg("y.md", "dois")]).status.code(), Some(0));
    assert_eq!(i.roda(&["--query", "um"], "").status.code(), Some(0));
}

/// A v0.1.0 regrava o manifesto sem a coluna `namespace`.
#[test]
fn manifesto_regravado_pela_v0_1_0_falha_fechado() {
    let i = Indice::com("a", &[reg("x.md", "um")]);
    i.sql("UPDATE index_manifest SET namespace = NULL, schema_version = 1;");
    recusa(&i.consulta("a", "um", &[]), "index_namespace_missing");
    recusa(
        &i.indexa(&["--namespace", "a"], &[reg("y.md", "dois")]),
        "index_namespace_mismatch: index=(none) run=a",
    );
}

#[test]
fn contrato_antigo_le_indice_com_namespace_sem_mudar_a_saida() {
    let i = Indice::com("a", &[rotulado("x.md", "docs", "wiki")]);
    let out = i.roda(&["--query", "x"], "");
    assert_eq!(out.status.code(), Some(0));
    let e: Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(e["contract_version"], "1.0.0");
    let chaves: Vec<_> = e["hits"][0].as_object().expect("hit").keys().collect();
    assert_eq!(
        chaves,
        [
            "chunk_index",
            "distance",
            "excerpt",
            "id",
            "locator",
            "score"
        ]
    );
}

#[test]
fn filtros_somam_e_registro_sem_rotulo_nao_casa() {
    let i = Indice::com(
        "a",
        &[
            rotulado("docs/1.md", "docs", "wiki"),
            rotulado("docs/2.md", "docs", "git"),
            rotulado("src/3.rs", "code", "git"),
            reg("docs/4.md", "sem rótulo"),
        ],
    );
    let busca = |extra: &[&str]| {
        let e = i.envelope("a", "qualquer", extra);
        let mut v: Vec<String> = ids(&e).iter().map(|s| s.to_string()).collect();
        v.sort();
        v
    };
    assert_eq!(busca(&[]).len(), 4);
    assert_eq!(busca(&["--corpus", "docs"]), ["docs/1.md", "docs/2.md"]);
    assert_eq!(busca(&["--source", "git"]), ["docs/2.md", "src/3.rs"]);
    assert_eq!(
        busca(&["--corpus", "docs", "--source", "git"]),
        ["docs/2.md"]
    );
    assert_eq!(busca(&["--path-prefix", "docs/"]).len(), 3);
    assert!(busca(&["--corpus", "doc"]).is_empty());
    for curinga in ["%", "docs_", "*", "DOCS/"] {
        assert!(busca(&["--path-prefix", curinga]).is_empty(), "{curinga}");
    }

    let e = i.envelope("a", "qualquer", &["--corpus", "docs"]);
    assert_eq!(
        e["filters"],
        json!({"corpus": "docs", "source": null, "path_prefix": null})
    );
    assert_eq!(e["hits"][0]["corpus"], "docs");
}

/// O filtro vale antes do corte: o resultado fora do escopo mais próximo não ocupa a vaga.
#[test]
fn filtro_vale_antes_do_top_k() {
    let mut regs = vec![
        json!({"path": "perto.md", "excerpt": "alvo", "corpus": "fora"}),
        json!({"path": "longe.md", "excerpt": "outra coisa", "corpus": "dentro"}),
    ];
    regs.extend(
        (0..50).map(|n| json!({"path": format!("p{n}"), "excerpt": "alvo", "corpus": "fora"})),
    );
    let i = Indice::com("a", &regs);
    let e = i.envelope("a", "alvo", &["--corpus", "dentro", "--top-k", "1"]);
    assert_eq!(ids(&e), ["longe.md"]);
}

#[test]
fn empate_no_corte_nao_depende_da_ordem_de_insercao() {
    let mut regs: Vec<Value> = (0..60)
        .map(|n| reg(&format!("p{n:02}.md"), "igual"))
        .collect();
    let esperado: Vec<String> = (0..50).map(|n| format!("p{n:02}.md")).collect();
    let args = ["--top-k", "50"];
    let crescente = Indice::com("a", &regs).envelope("a", "igual", &args);
    regs.reverse();
    let decrescente = Indice::com("a", &regs).envelope("a", "igual", &args);
    assert_eq!(ids(&crescente), esperado);
    assert_eq!(crescente["hits"], decrescente["hits"]);
}

#[test]
fn mesma_consulta_da_a_mesma_saida_byte_a_byte() {
    let i = Indice::com("a", &[reg("x.md", "um"), reg("y.md", "dois")]);
    let extra = ["--budget", "4", "--budget-unit", "utf8-bytes"];
    let um = i.consulta("a", "um", &extra).stdout;
    assert!(!um.is_empty());
    assert_eq!(um, i.consulta("a", "um", &extra).stdout);
}

#[test]
fn namespace_do_registro_e_ignorado_e_rotulo_invalido_pula() {
    let longo = "x".repeat(257);
    let i = Indice::novo();
    let out = i.indexa(
        &["--namespace", "a"],
        &[
            json!({"path": "ok.md", "excerpt": "t", "namespace": "b", "corpus": null}),
            json!({"path": "vazio.md", "excerpt": "t", "corpus": ""}),
            json!({"path": "longo.md", "excerpt": "t", "source": longo}),
            json!({"path": "controle.md", "excerpt": "t", "source": "a\tb"}),
            json!({"path": "numero.md", "excerpt": "t", "corpus": 7}),
        ],
    );
    assert_eq!(out.status.code(), Some(0), "{}", erro(&out));
    assert_eq!(erro(&out).matches("invalid corpus/source").count(), 4);
    assert_eq!(ids(&i.envelope("a", "t", &[])), ["ok.md"]);
}

/// Sem `--namespace`, um produtor que já manda `source` de outro tipo segue como antes.
#[test]
fn sem_namespace_os_rotulos_sao_ignorados() {
    let i = Indice::novo();
    let out = i.indexa(
        &[],
        &[json!({"path": "a", "excerpt": "t", "source": {"x": 1}})],
    );
    assert_eq!(out.status.code(), Some(0), "{}", erro(&out));
}

#[test]
fn adaptador_do_quati_tambem_recebe_rotulos() {
    let i = Indice::com(
        "a",
        &[
            json!({"type": "file", "relPath": "q.md", "excerptStatus": "EXCERPT_OK",
                 "excerpt": "t", "hash": "abc", "corpus": "inv"}),
        ],
    );
    let e = i.envelope("a", "t", &["--corpus", "inv"]);
    assert_eq!(ids(&e), ["q.md"]);
    assert_eq!(e["hits"][0]["source_hash"], "abc");
}

#[test]
fn combinacoes_de_flags_recusadas() {
    let i = Indice::com("a", &[reg("x.md", "um")]);
    let v2 = ["--query", "um", "--contract", "2.0.0", "--namespace", "a"];
    let com = |extra: &[&'static str]| [&v2[..], extra].concat();
    recusa(
        &i.roda(&["--query", "um", "--contract", "3.0.0"], ""),
        "contract_unsupported: 3.0.0 (use 1.0.0 or 2.0.0)",
    );
    for args in [
        vec!["--query", "um", "--contract", "2.0.0"],
        vec!["--query", "um", "--namespace", "a"],
        vec!["--query", "um", "--corpus", "docs"],
        vec![
            "--query",
            "um",
            "--budget",
            "9",
            "--budget-unit",
            "utf8-bytes",
        ],
        vec!["--contract", "2.0.0"],
        vec!["--namespace", "a", "--corpus", "docs"],
        vec!["--namespace", ""],
        vec!["--namespace", "a\nb"],
        com(&["--allow-stale-index"]),
        com(&["--top-k", "4097"]),
        com(&["--corpus", ""]),
        com(&["--path-prefix", ""]),
        com(&["--path-prefix", "a\tb"]),
        com(&["--budget", "9"]),
        com(&["--budget-unit", "utf8-bytes"]),
        com(&["--budget", "0", "--budget-unit", "utf8-bytes"]),
        com(&["--budget", "9", "--budget-unit", "chars"]),
        com(&["--budget", "9", "--budget-unit", "tokens"]),
        com(&["--count-profile", "x"]),
        com(&[
            "--budget",
            "9",
            "--budget-unit",
            "utf8-bytes",
            "--count-profile",
            "x",
        ]),
    ] {
        let out = i.roda(&args, "");
        assert!(
            erro(&out).contains("lynx: fatal: contract_args: "),
            "{args:?}: {}",
            erro(&out)
        );
        recusa(&out, "contract_args: ");
    }
}

/// Sem perfil fixado, pedir tokens falha. Nunca vira estimativa nem contagem do embedder.
#[test]
fn tokens_com_perfil_desconhecido_falha_fechado() {
    let i = Indice::com("a", &[reg("x.md", "um")]);
    let extra = [
        "--budget",
        "9",
        "--budget-unit",
        "tokens",
        "--count-profile",
        "x",
    ];
    recusa(&i.consulta("a", "um", &extra), "count_profile_unknown: x");
}

#[test]
fn orcamento_em_bytes_pela_tabela_de_casos() {
    // Custos em bytes: a.md = 4 ("ação" tem 6), pela ordem de distância do empate em `path`.
    let i = Indice::com(
        "a",
        &[
            reg("1.md", "ação"),
            reg("2.md", "ação"),
            reg("3.md", "ação"),
        ],
    );
    let com = |limite: &str| {
        i.envelope(
            "a",
            "ação",
            &["--budget", limite, "--budget-unit", "utf8-bytes"],
        )
    };
    for (limite, selecionados, usado) in [
        ("5", 0, 0),
        ("6", 1, 6),
        ("12", 2, 12),
        ("17", 2, 12),
        ("18446744073709551615", 3, 18),
    ] {
        let e = com(limite);
        assert_eq!(ids(&e).len(), selecionados, "limite {limite}");
        assert_eq!(e["budget"]["used"], usado, "limite {limite}");
        assert_eq!(
            e["rejected"].as_array().expect("rejected").len(),
            3 - selecionados
        );
    }
}

#[test]
fn trecho_grande_e_pulado_e_o_proximo_entra() {
    let grande = "g".repeat(100);
    let i = Indice::com("a", &[reg("grande.md", &grande), reg("z.md", "🦊")]);
    let e = i.envelope(
        "a",
        &grande,
        &["--budget", "10", "--budget-unit", "utf8-bytes"],
    );
    assert_eq!(ids(&e), ["z.md"]);
    assert_eq!(e["hits"][0]["rank"], 2);
    assert_eq!(e["budget"]["used"], 4);
    assert_eq!(
        e["rejected"],
        json!([{"rank": 1, "id": "grande.md", "cost": 100, "reason": "over_budget"}])
    );
}

#[test]
fn sem_candidatos_sai_com_zero() {
    let i = Indice::com("a", &[reg("x.md", "um")]);
    for extra in [vec!["--top-k", "0"], vec!["--corpus", "nenhum"]] {
        let e = i.envelope("a", "um", &extra);
        assert!(ids(&e).is_empty());
        assert_eq!(e["selection"]["considered"], 0);
    }
}

#[test]
fn consulta_nao_aparece_na_saida_nem_no_stderr() {
    let i = Indice::com("a", &[reg("x.md", "um")]);
    let out = i.consulta("a", "segredo-da-consulta", &[]);
    assert_eq!(out.status.code(), Some(0));
    let tudo = format!("{}{}", String::from_utf8_lossy(&out.stdout), erro(&out));
    assert!(!tudo.contains("segredo-da-consulta"));
}

/// A v0.1.0 grava registro a registro e deixa o manifesto para o fim. Morta no meio, ela
/// deixaria texto de outro projeto sob o namespace antigo. Este é o `upsert` dela.
#[test]
fn escrita_da_v0_1_0_em_indice_com_namespace_e_abortada() {
    let i = Indice::com("a", &[rotulado("x.md", "docs", "wiki")]);
    let antes = i.envelope("a", "x", &[]);
    for path in ["x.md", "novo.md"] {
        let r = latent_lynx::store::open(&i.db).expect("abrir").execute(
            "INSERT INTO documents (path, excerpt, excerpt_hash, source_hash, chunk_index, parent_id)
             VALUES (?1, 'segredo do projeto b', 'h', NULL, 0, NULL)
             ON CONFLICT(path) DO UPDATE SET excerpt = excluded.excerpt",
            [path],
        );
        let e = r.expect_err("a escrita antiga tem de falhar").to_string();
        assert!(e.contains("index_schema_unsupported"), "{e}");
    }
    assert_eq!(i.envelope("a", "x", &[]), antes);
}

/// Segunda barreira: uma linha de outro namespace nunca sai, mesmo que chegue ao arquivo.
#[test]
fn linha_de_outro_namespace_nao_sai() {
    let i = Indice::com("a", &[reg("x.md", "um"), reg("y.md", "dois")]);
    i.sql("UPDATE documents SET namespace = 'b' WHERE path = 'y.md';");
    assert_eq!(ids(&i.envelope("a", "dois", &[])), ["x.md"]);
}

#[test]
fn fingerprint_distingue_source_hash_ausente_de_vazio() {
    let fp = |r: Value| {
        let i = Indice::com("a", &[r]);
        i.envelope("a", "t", &[])["index"]["source_fingerprint"].clone()
    };
    let sem = fp(json!({"path": "x", "excerpt": "t"}));
    let vazio = fp(json!({"path": "x", "excerpt": "t", "source_hash": ""}));
    let corpus = fp(json!({"path": "x", "excerpt": "t", "corpus": "c"}));
    let source = fp(json!({"path": "x", "excerpt": "t", "source": "c"}));
    assert!(sem != vazio && sem != corpus && corpus != source);
}

#[test]
fn source_hash_invalido_pula_so_com_namespace() {
    let r = json!({"path": "x", "excerpt": "t", "source_hash": "a\tb"});
    let i = Indice::novo();
    assert_eq!(
        i.indexa(&[], std::slice::from_ref(&r)).status.code(),
        Some(0)
    );
    let i = Indice::novo();
    let out = i.indexa(&["--namespace", "a"], &[r]);
    assert_eq!(out.status.code(), Some(2), "{}", erro(&out));
}

/// Um valor de tipo errado pode ser um CPF: o motivo sai sem ele.
#[test]
fn valor_de_tipo_errado_nao_vai_para_o_stderr() {
    let i = Indice::novo();
    let out = i.indexa(&[], &[json!({"path": 12345678909u64, "excerpt": "t"})]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        erro(&out).contains("lynx: skip (malformed json"),
        "{}",
        erro(&out)
    );
    assert!(!erro(&out).contains("12345678909"), "{}", erro(&out));
}
