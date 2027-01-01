#!/usr/bin/env bash
# scripts/check-sbom.sh — gate dos SBOMs versionados: existem, são CycloneDX e estão em dia
#
# Regenera os dois arquivos com o scripts/generate-sbom.sh num mktemp -d e compara byte
# a byte com os do sbom/ (os do disco). Só lê o sbom/: quem regenera é o dev.
# Contrato: docs/adr/ADR-0003 ("Failure states", as linhas de check-sbom). A linha do
# hash do binário fica de fora: o arquivo versionado não tem digest (ADR-0010, item 2),
# então não há com o que comparar.
#
# Uso: scripts/check-sbom.sh [--manifest-path <Cargo.toml>] [--sbom-dir <dir>]
# Exit 0 com os dois em dia (sem saída), 1 em qualquer falha, com uma linha
# "check-sbom: fatal: <código>: <detalhe>" no stderr por arquivo com problema.

set -uo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP="sbom-application.cdx.json"
RUNTIME="sbom-runtime.cdx.json"

falha() { echo "check-sbom: fatal: $1: $2" >&2; }
fatal() { falha "$@"; exit 1; }

manifest="$REPO_ROOT/Cargo.toml"
sbom_dir="$REPO_ROOT/sbom"
regenerar="scripts/generate-sbom.sh"
while [ $# -gt 0 ]; do
    case "$1" in
        --manifest-path | --sbom-dir)
            [ -n "${2:-}" ] || fatal bad_args "$1 precisa de um valor"
            if [ "$1" = --sbom-dir ]; then
                sbom_dir="$2"
                regenerar+=" --out-dir $2"
            else
                manifest="$2"
                regenerar+=" --manifest-path $2"
            fi
            shift 2
            ;;
        *)
            fatal bad_args "opção desconhecida: $1"
            ;;
    esac
done

command -v jq >/dev/null 2>&1 || fatal jq_missing "jq não encontrado no PATH"

# Os dois são conferidos antes de sair, para a mensagem citar todos os problemas.
ruim=0
for nome in "$APP" "$RUNTIME"; do
    if [ ! -f "$sbom_dir/$nome" ]; then
        falha sbom_missing "$sbom_dir/$nome não existe; regenere com: $regenerar"
        ruim=1
    elif ! jq -e '.bomFormat == "CycloneDX"' "$sbom_dir/$nome" >/dev/null 2>&1; then
        falha sbom_invalid "$sbom_dir/$nome não é um JSON CycloneDX; regenere com: $regenerar"
        ruim=1
    fi
done
[ "$ruim" -eq 0 ] || exit 1

tmp=$(mktemp -d) || fatal regenerate_failed "mktemp falhou"
trap 'rm -rf -- "$tmp"' EXIT

if ! erro=$("$REPO_ROOT/scripts/generate-sbom.sh" --manifest-path "$manifest" \
        --out-dir "$tmp" 2>&1); then
    fatal regenerate_failed "não dá para dizer se os SBOMs estão em dia: $erro"
fi

for nome in "$APP" "$RUNTIME"; do
    if ! cmp -s -- "$tmp/$nome" "$sbom_dir/$nome"; then
        falha sbom_stale "$sbom_dir/$nome está desatualizado; regenere com: $regenerar"
        ruim=1
    fi
done
exit "$ruim"
