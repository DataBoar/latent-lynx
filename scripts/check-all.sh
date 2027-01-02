#!/usr/bin/env bash
# check-all.sh — gate LOCAL pre-PR do latent-lynx.
#
# Quarta porta do rollout (robin#53, sdk#39, stoat#24). Mesmo contrato de saida:
#   0 tudo verificado · 1 alguma falhou · 2 nada falhou MAS faltou ferramenta
#
# Proprio DESTE repo: crate unico na raiz, SEM workspace -- deny.toml existe;
# `cargo deny` so roda se o deny.toml existir, senao seria falha por ausencia de
# config, nao por problema real. CI remoto: `.github/workflows/ci.yml` (cargo)
# e `osv-scanner.yml`. Este script e o SSOT local (issue #15).
#
# Por que existe (2026-08-26): GHAS desligado nos privados; CodeQL nao
# substitui localmente (licenca free exclui codebase nao-open-source); Semgrep
# pode (LGPL-2.1). Roda sem runner e sem cota.
#
# Uso: scripts/check-all.sh [--skip-security | --security-only]
set -uo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"; cd "$REPO_ROOT" || exit
SKIP_SEC=0; SEC_ONLY=0
for a in "$@"; do case "$a" in
  --skip-security) SKIP_SEC=1 ;; --security-only) SEC_ONLY=1 ;;
  -h|--help) sed -n '1,16p' "$0"; exit 0 ;;
esac; done
if [ "$SKIP_SEC" -eq 1 ] && [ "$SEC_ONLY" -eq 1 ]; then
  echo "check-all: --skip-security e --security-only sao mutuamente exclusivos." >&2
  echo "           Juntos nao sobra etapa nenhuma para rodar." >&2; exit 1
fi
FALHAS=(); AUSENTES=()
_run() {
  local nome="$1"; shift
  local out; out="$(mktemp)" || { echo "check-all: mktemp falhou" >&2; exit 1; }
  printf '\033[36m--- %s\033[0m\n' "$nome" >&2
  if "$@" >"$out" 2>&1; then printf '\033[32m    %s: OK\033[0m\n' "$nome" >&2
  else printf '\033[31m    %s: FALHOU\033[0m\n' "$nome" >&2
       tail -25 "$out" | sed 's/^/      /' >&2; FALHAS+=("$nome"); fi
  rm -f "$out"
}
_need() { command -v "$1" >/dev/null 2>&1 && return 0
  printf '\033[33m    %s: AUSENTE — nao verificado (isto NAO e aprovacao)\033[0m\n' "$1" >&2
  AUSENTES+=("$1"); return 1; }

if [ "$SEC_ONLY" -eq 0 ]; then
  echo "=== check-all: tier Rust ===" >&2
  _run "cargo fmt --check" cargo fmt --all -- --check
  _run "cargo check"       cargo check --all-targets --locked
  _run "cargo check (candle)" cargo check --all-targets --features candle --locked
  _run "cargo test"        cargo test --all-targets --locked
  _run "cargo clippy"      cargo clippy --all-targets --locked -- -D warnings
  _run "cargo clippy (candle)" cargo clippy --all-targets --features candle --locked -- -D warnings
  if [ -n "${LYNX_MODEL_DIR:-}" ] && [ -d "$LYNX_MODEL_DIR" ]; then
    # Os testes rodam mesmo assim: sem o ALT, o aceitacao_m5_1 falha, e a falha vale.
    for v in LYNX_MODEL_DIR_ALT LYNX_RETRIEVAL_MODEL_DIRS; do
      [ -n "${!v:-}" ] && continue
      printf '\033[33m    cargo test (candle, pesos): %s ausente, nao verificado (isto NAO e aprovacao)\033[0m\n' "$v" >&2
      AUSENTES+=("$v")
    done
    _run "cargo test (candle, pesos)" cargo test --release --features candle --locked --test minilm_parity --test quati_candle_e2e --test aceitacao_m1_4 --test retrieval_suite --test index_model_guard --test aceitacao_m5_1 --lib
  else
    printf '\033[33m    cargo test (candle, pesos): LYNX_MODEL_DIR ausente — nao verificado (isto NAO e aprovacao)\033[0m\n' >&2
    AUSENTES+=("LYNX_MODEL_DIR")
  fi
  _run "release scripts" bash scripts/release/test.sh
  # Cada ferramenta e conferida sempre, para o aviso listar todas as que faltam.
  sbom_gera=1; sbom_testa=1
  _need jq || sbom_gera=0
  _need cargo-cyclonedx || sbom_gera=0
  if ! python3 -c 'import jsonschema' >/dev/null 2>&1; then
    printf '\033[33m    sbom scripts: python3-jsonschema ausente — nao verificado (isto NAO e aprovacao)\033[0m\n' >&2
    AUSENTES+=("python3-jsonschema"); sbom_testa=0
  fi
  [ "$sbom_gera" -eq 1 ] && _run "sbom atualizado" bash scripts/check-sbom.sh
  [ "$sbom_gera" -eq 1 ] && [ "$sbom_testa" -eq 1 ] && _run "sbom scripts" bash scripts/sbom/test.sh
  _need cargo-audit && _run "cargo audit" cargo audit
  if [ -f deny.toml ]; then
    _need cargo-deny && _run "cargo deny" cargo deny check advisories bans licenses sources
  else
    printf '\033[33m    cargo deny: sem deny.toml — nao verificado (isto NAO e aprovacao)\033[0m\n' >&2
    AUSENTES+=("deny.toml")
  fi
fi

if [ "$SKIP_SEC" -eq 0 ]; then
  echo "=== check-all: tier de seguranca ===" >&2
  _need gitleaks && _run "gitleaks" gitleaks detect --source . --no-banner --redact --log-opts=--all --log-level error
  # --allow-no-lockfiles: if Cargo.lock is missing, an empty scan is an honest
  # zero (exit 0), not exit 128. When the lockfile is present, osv-scanner still
  # reports real advisories (see issue #14).
  _need osv-scanner && _run "osv-scanner" osv-scanner scan source -r --config=osv-scanner.toml . --allow-no-lockfiles
  if [ -d .github/workflows ]; then
    _need zizmor && _run "zizmor" zizmor .github/workflows/ --persona=regular --min-severity=high
  fi
  _need semgrep && _run "semgrep" semgrep scan --config=p/rust --config=p/secrets \
                       --exclude=target --exclude=models --metrics=off --error --quiet .
fi
echo >&2; echo "========================================" >&2
[ ${#AUSENTES[@]} -gt 0 ] && { printf '\033[33mFERRAMENTAS AUSENTES (%d): %s\033[0m\n' "${#AUSENTES[@]}" "${AUSENTES[*]}" >&2
  echo "  Nao rodaram. O gate NAO cobriu o que elas cobririam." >&2; }
if [ ${#FALHAS[@]} -gt 0 ]; then
  printf '\033[31mcheck-all: FALHOU em %d etapa(s): %s\033[0m\n' "${#FALHAS[@]}" "${FALHAS[*]}" >&2; exit 1; fi
[ ${#AUSENTES[@]} -gt 0 ] && { printf '\033[33mcheck-all: sem falhas, mas COBERTURA INCOMPLETA.\033[0m\n' >&2; exit 2; }
printf '\033[32mcheck-all: OK — tudo verificado, nada falhou.\033[0m\n' >&2; exit 0
