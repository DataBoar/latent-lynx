//! Testes da própria marca de pendente (ADR-0004, `docs/arquitetura.md`, DB-1 a DB-4).

mod comum;
use comum::{escolher_pesos, pendente};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;

fn texto_do_panico(p: Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
}

/// DB-1: verificação que falha, com a marca, conta como pendente (passa).
#[test]
#[should_panic(expected = "PENDENTE[X-1]")]
fn db_1_verificacao_que_falha_conta_como_pendente() {
    pendente("X-1", || {
        assert_eq!(1, 2, "comportamento ainda não implementado");
    });
}

/// DB-2: verificação que passa retorna normalmente (o `should_panic` reprovaria).
#[test]
fn db_2_verificacao_que_passa_retorna() {
    pendente("X-2", || {});
}

/// DB-3: o pânico reemitido começa com o marcador e guarda a mensagem original.
#[test]
fn db_3_panico_tem_marcador_e_mensagem_original() {
    let r = catch_unwind(AssertUnwindSafe(|| {
        pendente("X-3", || panic!("mensagem original"));
    }));
    let msg = texto_do_panico(r.expect_err("pendente deveria reemitir o pânico"));
    assert!(msg.starts_with("PENDENTE[X-3]: "), "{msg}");
    assert!(msg.contains("mensagem original"), "{msg}");
}

/// DB-4: sem valor (ou vazio) é pendente; com valor, devolve o caminho. Não mexe no ambiente.
#[test]
fn db_4_escolher_pesos() {
    for valor in [None, Some(String::new())] {
        let r = catch_unwind(AssertUnwindSafe(|| escolher_pesos("X-4", valor.clone())));
        let msg = texto_do_panico(r.expect_err("sem pesos deveria ser pendente"));
        assert!(msg.contains("PENDENTE[X-4]"), "{msg}");
    }
    assert_eq!(
        escolher_pesos("X-4", Some("/pesos".into())),
        PathBuf::from("/pesos")
    );
}
