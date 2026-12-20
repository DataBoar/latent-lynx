#!/usr/bin/env bash
# scripts/generate-sbom.sh — SBOM CycloneDX das dependências Cargo, determinístico (M2.2)
#
# Gera <out-dir>/sbom-application.cdx.json com o cargo-cyclonedx 0.5.10 fixo,
# normalizado para ser idêntico byte a byte em qualquer máquina no mesmo commit.
# Contrato: docs/desenho/M2.2.md, seções "scripts/generate-sbom.sh" e "Normalização".
#
# Uso: scripts/generate-sbom.sh [--manifest-path <Cargo.toml>] [--out-dir <dir>]
# Exit 0 no sucesso, 1 em qualquer falha, com
# "generate-sbom: fatal: <código>: <detalhe>" no stderr e stdout vazio.

set -uo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CARGO_CYCLONEDX="${CARGO_CYCLONEDX:-cargo-cyclonedx}"

fatal() {
    echo "generate-sbom: fatal: $1: $2" >&2
    exit 1
}

manifest="$REPO_ROOT/Cargo.toml"
out_dir="$REPO_ROOT/sbom"
release_binary=""
release_output=""
while [ $# -gt 0 ]; do
    case "$1" in
        --manifest-path)
            [ $# -ge 2 ] || fatal argumento_invalido "--manifest-path precisa de um valor"
            manifest="$2"
            shift 2
            ;;
        --out-dir)
            [ $# -ge 2 ] || fatal argumento_invalido "--out-dir precisa de um valor"
            out_dir="$2"
            shift 2
            ;;
        --release-binary)
            [ $# -ge 2 ] || fatal argumento_invalido "--release-binary precisa de um valor"
            release_binary="$2"
            shift 2
            ;;
        --output)
            [ $# -ge 2 ] || fatal argumento_invalido "--output precisa de um valor"
            release_output="$2"
            shift 2
            ;;
        *)
            fatal argumento_invalido "opção desconhecida: $1"
            ;;
    esac
done

# Esqueleto do modo de release (incremento 1 da M2.3): só o esqueleto, exit 1.
if [ -n "$release_binary" ] || [ -n "$release_output" ]; then
    echo "generate-sbom: fatal: not implemented" >&2
    exit 1
fi

# Temporários: o arquivo lateral do cargo-cyclonedx (ao lado do Cargo.toml) e o
# temporário da normalização (dentro do out-dir). O trap apaga os dois em
# qualquer saída, com sucesso ou falha, para nenhum dos dois sobrar.
side_json=""
out_tmp=""
cleanup() {
    if [ -n "$side_json" ]; then
        rm -f -- "$side_json"
    fi
    if [ -n "$out_tmp" ]; then
        rm -f -- "$out_tmp"
    fi
}
trap cleanup EXIT

# Passo 1: jq existe.
command -v jq >/dev/null 2>&1 \
    || fatal jq_missing "jq não encontrado no PATH"

# Passo 2: o cargo-cyclonedx 0.5.10, exatamente.
ver_out=$("$CARGO_CYCLONEDX" cyclonedx --version 2>/dev/null) \
    || fatal cargo_cyclonedx_missing \
        "instale com: cargo install cargo-cyclonedx --version 0.5.10 --locked"
found_ver=$(printf '%s\n' "$ver_out" | head -n 1 | awk '{print $NF}')
[ "$found_ver" = "0.5.10" ] \
    || fatal cargo_cyclonedx_version "esperado 0.5.10, encontrado $found_ver"

# Caminho absoluto antes do cargo metadata: o passo 4 faz cd, e o workspace_root tem de ter a mesma forma.
case $manifest in
    /*) ;;
    *) manifest="$PWD/$manifest" ;;
esac

# Passo 3: cargo metadata com --locked (o Cargo.lock não pode ser reescrito).
meta_err=$(mktemp)
if ! meta=$(cargo metadata --locked --offline --format-version 1 --all-features \
        --manifest-path "$manifest" 2>"$meta_err"); then
    err_line=$(grep -m1 '^error:' "$meta_err" || echo "cargo metadata falhou sem linha 'error:'")
    rm -f -- "$meta_err"
    fatal cargo_metadata_failed "$err_line"
fi
rm -f -- "$meta_err"

ws=$(jq -r '.workspace_root' <<<"$meta") || fatal cargo_metadata_failed "workspace_root ausente"
root_id=$(jq -r '.resolve.root' <<<"$meta") || fatal cargo_metadata_failed "resolve.root ausente"
root_name=$(jq -r --arg id "$root_id" '.packages[] | select(.id == $id) | .name' <<<"$meta") \
    || fatal cargo_metadata_failed "pacote raiz não encontrado"
root_ver=$(jq -r --arg id "$root_id" '.packages[] | select(.id == $id) | .version' <<<"$meta") \
    || fatal cargo_metadata_failed "pacote raiz não encontrado"
[ -n "$ws" ] && [ -n "$root_id" ] && [ -n "$root_name" ] && [ "$root_name" != "null" ] \
    || fatal cargo_metadata_failed "metadata incompleto"

# Passo 4: a ferramenta, com o ambiente fixado, escreve <base>.json ao lado do
# Cargo.toml; o trap apaga.
mdir=$(dirname -- "$manifest")
base=".sbom-gen-$$"
side_json="$mdir/$base.json"
if ! (cd "$mdir" && CARGO_NET_OFFLINE=true SOURCE_DATE_EPOCH=0 \
        "$CARGO_CYCLONEDX" cyclonedx \
        --manifest-path "$manifest" \
        --format json --spec-version 1.5 \
        --all-features --target all \
        --override-filename "$base" -q >/dev/null); then
    fatal cargo_cyclonedx_failed "cargo-cyclonedx saiu com erro"
fi
[ -f "$side_json" ] || fatal cargo_cyclonedx_failed "arquivo $side_json não apareceu"

# Passo 5: normalização (DM2.2-c), para um temporário dentro do out-dir.
#   1. toda ocorrência do resolve.root vira path+file://.#<name>@<version>
#   2. qualquer outra ocorrência de file://<workspace_root> vira file://.
#   3. serialNumber e metadata.timestamp apagados
#   4. components por name+version, dependencies por ref, dependsOn em ordem,
#      chaves em ordem (-S), uma quebra de linha no fim
mkdir -p -- "$out_dir"
out_tmp="$out_dir/.sbom-norm-$$"
if ! jq -S --indent 2 \
    --arg root "$root_id" \
    --arg canon "path+file://.#${root_name}@${root_ver}" \
    --arg ws "$ws" '
    def rep($f; $t): if type == "string" then (split($f) | join($t)) else . end;
    walk(if type == "string" then rep($root; $canon) else . end)
    | walk(if type == "string" then rep("file://" + $ws; "file://.") else . end)
    | del(.serialNumber)
    | del(.metadata.timestamp)
    | .components |= sort_by(.name, .version)
    | .dependencies |= (map(if has("dependsOn") then .dependsOn |= sort else . end) | sort_by(.ref))
    ' "$side_json" >"$out_tmp"; then
    fatal normalize_failed "jq não conseguiu normalizar"
fi

# Qualquer string que ainda contenha o workspace_root é falha.
if grep -qF -- "$ws" "$out_tmp"; then
    fatal normalize_failed "workspace_root sobrou na normalização"
fi

# Só no fim o mv para o nome final: qualquer falha antes deixa o arquivo
# anterior intacto, e o trap leva o temporário embora.
mv -f -- "$out_tmp" "$out_dir/sbom-application.cdx.json" \
    || fatal normalize_failed "não consegui gravar o arquivo final"
out_tmp=""
