#!/usr/bin/env bash
# scripts/generate-sbom.sh — SBOM CycloneDX das dependências e do binário, determinístico
#
# Gera <out-dir>/sbom-application.cdx.json (dependências, cargo-cyclonedx 0.5.10) e
# <out-dir>/sbom-runtime.cdx.json (identidade do executável), normalizados para ser
# idênticos byte a byte em qualquer máquina no mesmo commit. O modo de release
# (--release-binary <binário> --output <arquivo>) escreve só o documento do binário,
# com o SHA-256 do binário; sem cargo-cyclonedx e sem tocar o sbom/.
# Contrato: docs/desenho/M2.2.md e docs/desenho/M2.3.md.
#
# Uso: scripts/generate-sbom.sh [--manifest-path <Cargo.toml>] [--out-dir <dir>]
#      scripts/generate-sbom.sh --release-binary <binário> --output <arquivo> [--manifest-path <Cargo.toml>]
# Exit 0 no sucesso, 1 em qualquer falha, com
# "generate-sbom: fatal: <código>: <detalhe>" no stderr e stdout vazio.

set -uo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CARGO_CYCLONEDX="${CARGO_CYCLONEDX:-cargo-cyclonedx}"
RUNTIME_TARGET="x86_64-unknown-linux-gnu"
RUNTIME_FEATURES="candle"

fatal() {
    echo "generate-sbom: fatal: $1: $2" >&2
    exit 1
}

manifest="$REPO_ROOT/Cargo.toml"
out_dir="$REPO_ROOT/sbom"
out_dir_given=0
release_mode=0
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
            [ -n "${2:-}" ] || fatal argumento_invalido "--out-dir precisa de um valor"
            out_dir="$2"
            out_dir_given=1
            shift 2
            ;;
        --release-binary)
            [ $# -ge 2 ] || fatal argumento_invalido "--release-binary precisa de um valor"
            release_mode=1
            release_binary="$2"
            shift 2
            ;;
        --output)
            [ $# -ge 2 ] || fatal argumento_invalido "--output precisa de um valor"
            release_mode=1
            release_output="$2"
            shift 2
            ;;
        *)
            fatal argumento_invalido "opção desconhecida: $1"
            ;;
    esac
done

# Caminho absoluto antes de qualquer cargo metadata: os passos fazem cd, e o
# workspace_root tem de ter a mesma forma nos dois modos.
case $manifest in
    /*) ;;
    *) manifest="$PWD/$manifest" ;;
esac

# O cargo resolve ".." no texto do caminho, e o sistema resolve depois do symlink:
# quando os dois discordam, são dois Cargo.toml diferentes (D2.2-18). O cd -L faz a
# conta do cargo. Pasta inexistente passa aqui e cai no erro do cargo metadata.
mdir=$(dirname -- "$manifest")
if [ "$(cd -L -- "$mdir" 2>/dev/null && pwd -P)" != "$(cd -P -- "$mdir" 2>/dev/null && pwd -P)" ]; then
    fatal argumento_invalido "--manifest-path com \"..\" através de um symlink; use o caminho sem \"..\": $manifest"
fi

# Temporários: o arquivo lateral do cargo-cyclonedx (ao lado do Cargo.toml), o
# temporário normalizado das dependências, o temporário do documento do binário
# e o temporário do modo de release. O trap apaga todos em qualquer saída,
# com sucesso ou falha, para nenhum sobrar.
side_json=""
out_tmp=""
run_tmp=""
rel_tmp=""
cleanup() {
    if [ -n "$side_json" ]; then
        rm -f -- "$side_json"
    fi
    if [ -n "$out_tmp" ]; then
        rm -f -- "$out_tmp"
    fi
    if [ -n "$run_tmp" ]; then
        rm -f -- "$run_tmp"
    fi
    if [ -n "$rel_tmp" ]; then
        rm -f -- "$rel_tmp"
    fi
}
trap cleanup EXIT

# Monta o documento do binário (M2.3, DM2.3-a), só com jq. $1: versão;
# $2: hash SHA-256 ("" omite o campo hashes). Saída: o JSON normalizado
# (chaves em ordem, indent 2, quebra de linha no fim).
build_runtime_doc() {
    local ver="$1" hash="${2:-}"
    jq -S --indent 2 -n \
        --arg ver "$ver" \
        --arg target "$RUNTIME_TARGET" \
        --arg features "$RUNTIME_FEATURES" \
        --arg hash "$hash" '
        {
            bomFormat: "CycloneDX",
            specVersion: "1.5",
            version: 1,
            metadata: {
                component:
                    ({
                        "bom-ref": ("latent-lynx@" + $ver),
                        name: "latent-lynx",
                        type: "application",
                        version: $ver,
                        properties: [
                            {name: "cdx:rustc:sbom:target:triple", value: $target},
                            {name: "latent-lynx:cargo:features", value: $features}
                        ]
                    }
                    + (if $hash != "" then {hashes: [{alg: "SHA-256", content: $hash}]} else {} end))
            }
        }
    '
}

# Lê a versão do pacote latent-lynx no manifest; só isso, não confere o Cargo.lock.
# Fora do modo de release, um manifest de um pacote só com outro nome também serve
# (as fixtures dos testes); no de release, a versão de outro pacote seria evidência falsa.
# No sucesso imprime a versão; no falho imprime a linha 'error:' do cargo.
version_of() {
    local mf="$1" m meta_err err_line
    meta_err=$(mktemp)
    if ! m=$(cargo metadata --no-deps --offline --format-version 1 \
            --manifest-path "$mf" 2>"$meta_err"); then
        err_line=$(grep -m1 '^error:' "$meta_err" || echo "cargo metadata falhou sem linha 'error:'")
        rm -f -- "$meta_err"
        printf '%s\n' "$err_line"
        return 1
    fi
    rm -f -- "$meta_err"
    if ! meta=$(jq -r --argjson release "$release_mode" '
            .packages
            | (map(select(.name == "latent-lynx"))[0]
                // (if $release == 0 and length == 1 then .[0] else null end))
            | .version' <<<"$m"); then
        echo "version ausente no metadata"
        return 1
    fi
    if [ -z "$meta" ] || [ "$meta" = "null" ]; then
        echo "pacote latent-lynx ausente no metadata de $mf"
        return 1
    fi
    printf '%s\n' "$meta"
}

# ===== Modo de release: escreve só o <arquivo>, com o SHA-256 do binário. =====
if [ "$release_mode" -eq 1 ]; then
    if [ -z "$release_binary" ] || [ -z "$release_output" ] || [ "$out_dir_given" -eq 1 ]; then
        fatal bad_args "--release-binary e --output entram juntos, sem valor vazio e sem --out-dir"
    fi

    # a mesma regra do scripts/release/package.sh (existe, é regular e é executável),
    # mais a leitura, que o digest exige.
    if [ ! -f "$release_binary" ] || [ ! -x "$release_binary" ] || [ ! -r "$release_binary" ]; then
        fatal binary_missing "$release_binary"
    fi

    # não sobrescreve; a pasta de destino tem de existir.
    if [ -e "$release_output" ]; then
        fatal output_exists "$release_output"
    fi
    rel_outdir=$(dirname -- "$release_output")
    if [ ! -d "$rel_outdir" ]; then
        fatal output_dir_missing "$rel_outdir"
    fi

    command -v jq >/dev/null 2>&1 \
        || fatal jq_missing "jq não encontrado no PATH"

    if ! rel_ver=$(version_of "$manifest"); then
        fatal cargo_metadata_failed "$rel_ver"
    fi

    # Sem digest não há SBOM de release: a falha do sha256sum, ou uma saída que não
    # seja um SHA-256, para aqui. Pelo stdin, um nome com "\" não muda a saída.
    bin_hash=$(sha256sum <"$release_binary" | cut -d ' ' -f1) \
        || fatal binary_missing "não consegui ler $release_binary"
    [[ $bin_hash =~ ^[0-9a-f]{64}$ ]] \
        || fatal binary_missing "sha256sum não devolveu um SHA-256 para $release_binary"

    rel_tmp="$rel_outdir/.sbom-rel-$$"
    if ! build_runtime_doc "$rel_ver" "$bin_hash" >"$rel_tmp"; then
        fatal normalize_failed "jq não conseguiu montar o documento do binário"
    fi
    mv -f -- "$rel_tmp" "$release_output" \
        || fatal normalize_failed "não consegui gravar o arquivo final"
    rel_tmp=""
    exit 0
fi

# ===== Modo normal: escreve os dois arquivos no out-dir. =====

# Passo 1: jq existe.
command -v jq >/dev/null 2>&1 \
    || fatal jq_missing "jq não encontrado no PATH"

# Passo 2: o documento do binário, num temporário dentro do out-dir; a versão
# vem do cargo metadata --no-deps (sem conferir o Cargo.lock).
mkdir -p -- "$out_dir"
run_tmp="$out_dir/.sbom-run-$$"
if ! run_ver=$(version_of "$manifest"); then
    fatal cargo_metadata_failed "$run_ver"
fi
if ! build_runtime_doc "$run_ver" "" >"$run_tmp"; then
    fatal normalize_failed "jq não conseguiu montar o documento do binário"
fi

# Passo 3: o cargo-cyclonedx 0.5.10, exatamente.
ver_out=$("$CARGO_CYCLONEDX" cyclonedx --version 2>/dev/null) \
    || fatal cargo_cyclonedx_missing \
        "instale com: cargo install cargo-cyclonedx --version 0.5.10 --locked"
found_ver=$(printf '%s\n' "$ver_out" | head -n 1 | awk '{print $NF}')
[ "$found_ver" = "0.5.10" ] \
    || fatal cargo_cyclonedx_version "esperado 0.5.10, encontrado $found_ver"

# Passo 4: cargo metadata com --locked (o Cargo.lock não pode ser reescrito).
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

# Passo 5: a ferramenta, com o ambiente fixado, escreve <base>.json ao lado do
# Cargo.toml; o trap apaga.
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

# Passo 6: normalização (DM2.2-c), para um temporário dentro do out-dir.
#   1. toda ocorrência do resolve.root vira path+file://.#<name>@<version>
#   2. qualquer outra ocorrência de file://<workspace_root> vira file://.
#   3. serialNumber e metadata.timestamp apagados
#   4. components por name+version, dependencies por ref, dependsOn em ordem,
#      chaves em ordem (-S), uma quebra de linha no fim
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
# O mesmo caminho percent-encoded, como o cargo o grava no id de uma dependência
# local ("/a b" vira "/a%20b"): os dois lados são comparados já em @uri, e o "%25XX",
# que é um escape que já estava na string, volta a "%XX". Erro do jq também é falha.
if ! jq -e --arg ws "$ws" '
    ($ws | @uri) as $enc
    | all(.. | strings | select(contains("%"));
        @uri | gsub("%25(?<h>[0-9A-Fa-f]{2})"; "%" + (.h | ascii_upcase))
        | contains($enc) | not)
    ' "$out_tmp" >/dev/null; then
    fatal normalize_failed "workspace_root percent-encoded sobrou na normalização"
fi

# Passo 7: só no fim os dois mv, o do binário primeiro. Qualquer falha antes
# deixa os dois arquivos anteriores intactos, e o trap leva os temporários.
mv -f -- "$run_tmp" "$out_dir/sbom-runtime.cdx.json" \
    || fatal normalize_failed "não consegui gravar o arquivo do binário"
run_tmp=""
mv -f -- "$out_tmp" "$out_dir/sbom-application.cdx.json" \
    || fatal normalize_failed "não consegui gravar o arquivo final"
out_tmp=""
