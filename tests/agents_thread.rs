//! Guard: root AGENTS.md keeps the complete-thread rule (latent-lynx#23).
//!
//! `cargo test` (default features) fails if the required phrases disappear.
//! Epic context: DataBoar/data-boar#1953 — this test does not close that issue.

#[test]
fn agents_md_requires_complete_thread_read() {
    let text = include_str!("../AGENTS.md");
    for needle in [
        "corpo completo da issue",
        "comentários paginados",
        "achados inline",
        "reviews",
        "implementar",
        "commitar",
        "fechar",
        "declarar pronto",
        "título",
        "primeira página",
        "Closes",
        "Fixes",
        "data-boar#1953",
    ] {
        assert!(
            text.contains(needle),
            "AGENTS.md is missing the thread-reading phrase `{needle}`"
        );
    }
}
