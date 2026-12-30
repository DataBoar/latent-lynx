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
