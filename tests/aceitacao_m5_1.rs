//! Aceitação da M5.1 (#56): registro de modelos e id/hash do modelo no índice.
//!
//! Caixa-preta pelo binário (`docs/desenho/M5.1.md`, A5.1-1 a A5.1-6), com a
//! marca de pendente do ADR-0004. A preparação e a execução ficam fora do
//! `pendente`; dentro dele, só as asserções sobre o que já foi coletado.
//!
//! Pesos: `LYNX_MODEL_DIR` (bundle do MiniLM-L6) e `LYNX_MODEL_DIR_ALT`
//! (bundle do modelo escolhido pela suíte; com `escolhido: null`, o L12).
//! Os ids e os sha256 esperados vêm da tabela do registro do desenho, copiada
//! aqui; o sha256 dos arquivos é calculado pelo próprio teste, sem a biblioteca.
//!
//! O A5.1-7 (as 4 consultas da issue no top 3) entra depois do commit da suíte
//! de retrieval e só se o `escolhido` não for `null` (desenho, A5.1-7).

mod comum;
use comum::{escolher_pesos, pendente, pesos_ou_pendente};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Mutex, OnceLock};

const BIN: &str = env!("CARGO_BIN_EXE_latent-lynx");

/// Id do MiniLM-L6 no registro (não muda desde a v0.1.0, DM5.1-e).
const ID_L6: &str = "candle-minilm-l6-v2";

/// Cópia da tabela do registro do desenho: sha256 do `model.safetensors` → id.
const REGISTRO: &[(&str, &str)] = &[
    (
        "53aa51172d142c89d9012cce15ae4d6cc0ca6895895114379cacb4fab128d9db",
        ID_L6,
    ),
    (
        "eaa086f0ffee582aeb45b36e34cdd1fe2d6de2bef61f8a559a1bbc9bd955917b",
        "candle-paraphrase-multilingual-minilm-l12-v2",
    ),
    (
        "1a55775f53449dac10a2bcbc312469fac40b96d53198c407081a831f81c98477",
        "candle-multilingual-e5-small",
    ),
];

fn amostra() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/sample.jsonl")
}

/// Roda o binário. `stdin`: um arquivo (modo index) ou nada (`Stdio::null`).
fn rodar(args: &[&str], stdin: Option<&Path>) -> Output {
    let entrada = match stdin {
        Some(p) => Stdio::from(File::open(p).expect("abrir o JSONL de entrada")),
        None => Stdio::null(),
    };
    Command::new(BIN)
        .args(args)
        .stdin(entrada)
        .output()
        .expect("rodar o binário")
}

fn texto(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn s(p: &Path) -> &str {
    p.to_str().expect("caminho UTF-8")
}

/// sha256 hex minúsculo de um arquivo, lido em blocos. Os pesos têm ~470 MB e
/// o teste roda em debug, então cada caminho é calculado uma vez por processo.
fn sha256_arquivo(p: &Path) -> String {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, String>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(h) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(p) {
        return h.clone();
    }
    let h = sha256_ler(p);
    cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(p.to_path_buf(), h.clone());
    h
}

fn sha256_ler(p: &Path) -> String {
    let mut f = File::open(p).unwrap_or_else(|e| panic!("abrir {}: {e}", p.display()));
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f
            .read(&mut buf)
            .unwrap_or_else(|e| panic!("ler {}: {e}", p.display()));
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    hex::encode(h.finalize())
}

/// Sha256 e id do bundle, pela tabela do desenho. Bundle fora da tabela é erro
/// de preparação (variável de ambiente errada), não falha da tarefa.
fn bundle(dir: &Path) -> (String, &'static str) {
    let sha = sha256_arquivo(&dir.join("model.safetensors"));
    let id = REGISTRO
        .iter()
        .find(|(h, _)| *h == sha)
        .map(|(_, id)| *id)
        .unwrap_or_else(|| {
            panic!(
                "preparação: {} tem model.safetensors sha256={sha}, fora da tabela do desenho",
                dir.display()
            )
        });
    (sha, id)
}

fn pesos_l6(id: &str) -> (PathBuf, String) {
    let dir = pesos_ou_pendente(id);
    let (sha, bid) = bundle(&dir);
    assert_eq!(
        bid, ID_L6,
        "preparação: LYNX_MODEL_DIR não é o bundle do L6"
    );
    (dir, sha)
}

fn pesos_alt(id: &str) -> (PathBuf, String, &'static str) {
    let dir = escolher_pesos(id, std::env::var("LYNX_MODEL_DIR_ALT").ok());
    let (sha, bid) = bundle(&dir);
    assert_ne!(
        bid, ID_L6,
        "preparação: LYNX_MODEL_DIR_ALT precisa ser outro modelo que não o L6"
    );
    (dir, sha, bid)
}

/// `(embed_model, embed_weights_sha256)` do manifesto, ou `None` se o DB não
/// existe ou não tem manifesto legível. Coleta tolerante: nunca entra em pânico.
fn manifesto(db: &Path) -> Option<(String, Option<String>)> {
    if !db.exists() {
        return None;
    }
    let conn =
        rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .ok()?;
    conn.query_row(
        "SELECT embed_model, embed_weights_sha256 FROM index_manifest",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .ok()
}

/// Todas as linhas de uma tabela, em texto, para comparar antes e depois.
fn linhas(db: &Path, tabela: &str) -> Vec<String> {
    let conn =
        rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .expect("abrir o DB só leitura");
    let mut st = conn
        .prepare(&format!("SELECT * FROM {tabela} ORDER BY rowid"))
        .expect("preparar o SELECT");
    let n = st.column_count();
    st.query_map([], |r| {
        let mut l = Vec::with_capacity(n);
        for i in 0..n {
            l.push(format!("{:?}", r.get::<_, rusqlite::types::Value>(i)?));
        }
        Ok(l.join("|"))
    })
    .expect("ler as linhas")
    .collect::<Result<_, _>>()
    .expect("ler as linhas")
}

/// Indexa `fixtures/sample.jsonl` num DB com o bundle dado: é o "dado" dos
/// testes, então falha aqui reprova o teste (fora do `pendente`).
fn indexar_dado(db: &Path, pesos: &Path) {
    let out = rodar(
        &[
            "--db",
            s(db),
            "--embedder",
            "candle",
            "--model-dir",
            s(pesos),
        ],
        Some(&amostra()),
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "preparação: indexar com {} falhou: {}",
        pesos.display(),
        texto(&out.stderr)
    );
}

#[test]
#[should_panic(expected = "PENDENTE[A5.1-1]")]
fn a5_1_1_index_l6_grava_id_e_hash_do_modelo() {
    let (pesos, sha) = pesos_l6("A5.1-1");
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    let out = rodar(
        &[
            "--db",
            s(&db),
            "--embedder",
            "candle",
            "--model-dir",
            s(&pesos),
        ],
        Some(&amostra()),
    );
    let stderr = texto(&out.stderr);
    let man = manifesto(&db);
    pendente("A5.1-1", || {
        assert_eq!(out.status.code(), Some(0), "stderr: {stderr}");
        assert_eq!(
            man,
            Some((ID_L6.to_string(), Some(sha.clone()))),
            "manifesto (embed_model, embed_weights_sha256)"
        );
    });
}

#[test]
#[should_panic(expected = "PENDENTE[A5.1-2]")]
fn a5_1_2_index_alt_grava_id_e_hash_do_modelo() {
    let (pesos, sha, id) = pesos_alt("A5.1-2");
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    let out = rodar(
        &[
            "--db",
            s(&db),
            "--embedder",
            "candle",
            "--model-dir",
            s(&pesos),
        ],
        Some(&amostra()),
    );
    let stderr = texto(&out.stderr);
    let man = manifesto(&db);
    pendente("A5.1-2", || {
        assert_eq!(out.status.code(), Some(0), "stderr: {stderr}");
        assert_eq!(
            man,
            Some((id.to_string(), Some(sha.clone()))),
            "manifesto (embed_model, embed_weights_sha256)"
        );
    });
}

#[test]
#[should_panic(expected = "PENDENTE[A5.1-3]")]
fn a5_1_3_consulta_com_outro_modelo_falha_com_embedder_mismatch() {
    let (l6, _) = pesos_l6("A5.1-3");
    let (alt, _, id_alt) = pesos_alt("A5.1-3");
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    indexar_dado(&db, &l6);
    let out = rodar(
        &[
            "--db",
            s(&db),
            "--embedder",
            "candle",
            "--model-dir",
            s(&alt),
            "--query",
            "x",
        ],
        None,
    );
    let stderr = texto(&out.stderr);
    let esperado =
        format!("lynx: fatal: stale_index:embedder_mismatch: index={ID_L6} query={id_alt}");
    pendente("A5.1-3", || {
        assert_eq!(out.status.code(), Some(1), "stderr: {stderr}");
        assert!(out.stdout.is_empty(), "stdout deveria ser vazio");
        assert!(
            stderr.contains(&esperado),
            "stderr sem `{esperado}`: {stderr}"
        );
    });
}

#[test]
#[should_panic(expected = "PENDENTE[A5.1-4]")]
fn a5_1_4_indexar_com_outro_modelo_recusa_e_nao_muda_o_db() {
    let (l6, _) = pesos_l6("A5.1-4");
    let (alt, _, id_alt) = pesos_alt("A5.1-4");
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    indexar_dado(&db, &l6);
    let docs_antes = linhas(&db, "documents");
    let man_antes = linhas(&db, "index_manifest");
    assert!(
        !docs_antes.is_empty(),
        "preparação: DB do L6 sem documentos"
    );
    let out = rodar(
        &[
            "--db",
            s(&db),
            "--embedder",
            "candle",
            "--model-dir",
            s(&alt),
        ],
        Some(&amostra()),
    );
    let stderr = texto(&out.stderr);
    let docs_depois = linhas(&db, "documents");
    let man_depois = linhas(&db, "index_manifest");
    let esperado = format!("index_model_mismatch:embedder: index={ID_L6} run={id_alt}");
    pendente("A5.1-4", || {
        assert_eq!(out.status.code(), Some(1), "stderr: {stderr}");
        assert!(
            stderr.contains(&esperado),
            "stderr sem `{esperado}`: {stderr}"
        );
        assert_eq!(docs_depois, docs_antes, "documents mudou");
        assert_eq!(man_depois, man_antes, "index_manifest mudou");
    });
}

#[test]
#[should_panic(expected = "PENDENTE[A5.1-5]")]
fn a5_1_5_bundle_desconhecido_falha_fechado_sem_criar_o_db() {
    let pesos = tempfile::tempdir().expect("diretório de pesos");
    std::fs::write(pesos.path().join("model.safetensors"), b"not a model").expect("gravar");
    std::fs::write(pesos.path().join("tokenizer.json"), b"{}").expect("gravar");
    std::fs::write(pesos.path().join("config.json"), b"{}").expect("gravar");
    let sha = hex::encode(Sha256::digest(b"not a model"));
    let esperado = format!("unknown model bundle: model.safetensors sha256={sha}");

    let mut coletas = Vec::new();
    for (modo, query) in [("index", false), ("query", true)] {
        let dir = tempfile::tempdir().expect("diretório temporário");
        let db = dir.path().join("lynx.db");
        let mut args = vec![
            "--db",
            s(&db),
            "--embedder",
            "candle",
            "--model-dir",
            s(pesos.path()),
        ];
        let entrada = amostra();
        let out = if query {
            args.extend(["--query", "x"]);
            rodar(&args, None)
        } else {
            rodar(&args, Some(&entrada))
        };
        let restos: Vec<_> = std::fs::read_dir(dir.path())
            .expect("ler o diretório do --db")
            .filter_map(|e| e.ok().map(|e| e.file_name()))
            .collect();
        coletas.push((modo, out.status.code(), texto(&out.stderr), restos));
    }
    pendente("A5.1-5", || {
        for (modo, code, stderr, restos) in &coletas {
            assert_eq!(*code, Some(1), "{modo}: stderr: {stderr}");
            assert!(
                stderr.contains(&esperado),
                "{modo}: stderr sem `{esperado}`: {stderr}"
            );
            assert!(restos.is_empty(), "{modo}: arquivos criados: {restos:?}");
        }
    });
}

#[test]
#[should_panic(expected = "PENDENTE[A5.1-6]")]
fn a5_1_6_indice_da_v0_1_0_com_hash_nulo_abre_e_ganha_o_hash() {
    let (l6, sha) = pesos_l6("A5.1-6");
    let dir = tempfile::tempdir().expect("diretório temporário");
    let db = dir.path().join("lynx.db");
    indexar_dado(&db, &l6);
    {
        // O que a v0.1.0 gravava: hash nulo sob o id do L6.
        let conn = rusqlite::Connection::open(&db).expect("abrir o DB");
        let n = conn
            .execute("UPDATE index_manifest SET embed_weights_sha256 = NULL", [])
            .expect("anular o hash");
        assert_eq!(n, 1, "preparação: o manifesto deveria ter 1 linha");
    }
    let qry = rodar(
        &[
            "--db",
            s(&db),
            "--embedder",
            "candle",
            "--model-dir",
            s(&l6),
            "--query",
            "hello lynx sample",
        ],
        None,
    );
    let qry_err = texto(&qry.stderr);
    let envelope: Option<serde_json::Value> = serde_json::from_slice(&qry.stdout).ok();
    let idx = rodar(
        &[
            "--db",
            s(&db),
            "--embedder",
            "candle",
            "--model-dir",
            s(&l6),
        ],
        Some(&amostra()),
    );
    let idx_err = texto(&idx.stderr);
    let man = manifesto(&db);
    pendente("A5.1-6", || {
        assert_eq!(qry.status.code(), Some(0), "query stderr: {qry_err}");
        let env = envelope.as_ref().expect("stdout da consulta não é JSON");
        assert_eq!(env["kind"], "lynx_query_hits", "envelope: {env}");
        assert!(
            env["hits"].as_array().is_some_and(|h| !h.is_empty()),
            "consulta sem hits: {env}"
        );
        assert_eq!(idx.status.code(), Some(0), "index stderr: {idx_err}");
        assert_eq!(
            man,
            Some((ID_L6.to_string(), Some(sha.clone()))),
            "o hash nulo deveria virar o sha do model.safetensors"
        );
    });
}
