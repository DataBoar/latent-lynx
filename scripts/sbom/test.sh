#!/usr/bin/env bash
# scripts/sbom/test.sh — testes D da tarefa M2.2 (issue #37)
# D2.2-1 (premissas) e D2.2-2 a D2.2-13, D2.2-15, D2.2-16
# Formato igual ao scripts/release/test.sh: exit 0 se todos passam, 1 se algum falha.
# Sem git, sem rede; fixtures sempre copiadas para mktemp -d com cleanup.

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
SBOM_GEN="$REPO_ROOT/scripts/generate-sbom.sh"
VALIDATE="$SCRIPT_DIR/validate.py"
FIXTURES="$SCRIPT_DIR/fixtures"
CHECK_ALL="$REPO_ROOT/scripts/check-all.sh"

PASS=0
FAIL=0

# O D2.2-1 roda a ferramenta no repositório com --override-filename; o arquivo
# sai ao lado do Cargo.toml da raiz. Este trap garante que nada sobra.
trap 'rm -f "$REPO_ROOT/sbom-premise-probe.json"' EXIT

# Gera o SBOM com o script para um out-dir; falha se o script falhar ou o
# arquivo não aparecer. $1: out-dir; $2: argumentos extras (ex.: --manifest-path).
gen_ok() {
    local outdir="$1" extra="${2:-}"
    local -a ex
    read -r -a ex <<<"$extra"
    "$SBOM_GEN" --out-dir "$outdir" "${ex[@]}" >/dev/null 2>&1 || return 1
    [ -f "$outdir/sbom-application.cdx.json" ] || return 1
}

# D2.2-2 (T2.1): duas execuções do script, out-dirs diferentes, arquivos idênticos.
d222() {
    local T rc
    T=$(mktemp -d) || return 1
    mkdir -p "$T/o1" "$T/o2"
    gen_ok "$T/o1" || { rm -rf "$T"; return 1; }
    gen_ok "$T/o2" || { rm -rf "$T"; return 1; }
    [ -z "$(find "$REPO_ROOT" -maxdepth 1 -name '.sbom-gen-*')" ] || { rm -rf "$T"; return 1; }
    cmp -s "$T/o1/sbom-application.cdx.json" "$T/o2/sbom-application.cdx.json"
    rc=$?
    rm -rf "$T"
    return $rc
}

# D2.2-3: SOURCE_DATE_EPOCH, TZ e LC_ALL herdados do ambiente não mudam nada.
d223() {
    local T rc
    T=$(mktemp -d) || return 1
    mkdir -p "$T/o1" "$T/o2"
    gen_ok "$T/o1" || { rm -rf "$T"; return 1; }
    ( SOURCE_DATE_EPOCH=123 TZ=America/Sao_Paulo LC_ALL=C gen_ok "$T/o2" ) \
        || { rm -rf "$T"; return 1; }
    cmp -s "$T/o1/sbom-application.cdx.json" "$T/o2/sbom-application.cdx.json"
    rc=$?
    rm -rf "$T"
    return $rc
}

# D2.2-4: o resultado não depende do nome da pasta nem de symlink.
d224() {
    local T F1 F2 F3 BOMREF1 rc
    T=$(mktemp -d) || return 1
    fixture_copy crate-min "$T" || { rm -rf "$T"; return 1; }
    cp -r "$T/crate-min" "$T/outro"
    cp -r "$T/crate-min" "$T/real"
    ln -s "$T/real" "$T/link"
    mkdir -p "$T/o1" "$T/o2" "$T/o3"
    gen_ok "$T/o1" "--manifest-path $T/crate-min/Cargo.toml" \
        || { rm -rf "$T"; return 1; }
    gen_ok "$T/o2" "--manifest-path $T/outro/Cargo.toml" \
        || { rm -rf "$T"; return 1; }
    gen_ok "$T/o3" "--manifest-path $T/link/Cargo.toml" \
        || { rm -rf "$T"; return 1; }
    [ -z "$(find "$T" -name '.sbom-gen-*')" ] || { rm -rf "$T"; return 1; }
    F1="$T/o1/sbom-application.cdx.json"
    F2="$T/o2/sbom-application.cdx.json"
    F3="$T/o3/sbom-application.cdx.json"
    cmp -s "$F1" "$F2" || { rm -rf "$T"; return 1; }
    cmp -s "$F1" "$F3" || { rm -rf "$T"; return 1; }
    BOMREF1=$(jq -r '.metadata.component."bom-ref"' "$F1")
    [ "$BOMREF1" = "path+file://.#crate-min@0.1.0" ] || { rm -rf "$T"; return 1; }
    for F in "$F1" "$F2" "$F3"; do
        if grep -qF "$T" "$F" || grep -qE '/home/|/tmp/|/Users/' "$F"; then
            rm -rf "$T"
            return 1
        fi
    done
    rm -rf "$T"
    return 0
}

# D2.2-17: --manifest-path relativo à pasta de quem chama.
d2217() {
    local T rc
    T=$(mktemp -d) || return 1
    fixture_copy crate-min "$T" || { rm -rf "$T"; return 1; }
    cp -r "$T/crate-min" "$T/real"
    ln -s "$T/real" "$T/link"
    gen_ok "$T/abs" "--manifest-path $T/crate-min/Cargo.toml" || { rm -rf "$T"; return 1; }
    ( cd "$T" && gen_ok "$T/rel" "--manifest-path crate-min/Cargo.toml" ) || { rm -rf "$T"; return 1; }
    ( cd "$T/link" && gen_ok "$T/lnk" "--manifest-path Cargo.toml" ) || { rm -rf "$T"; return 1; }
    cmp -s "$T/abs/sbom-application.cdx.json" "$T/rel/sbom-application.cdx.json" \
        && cmp -s "$T/abs/sbom-application.cdx.json" "$T/lnk/sbom-application.cdx.json" \
        && ! grep -qF -- "$T" "$T/lnk/sbom-application.cdx.json"
    rc=$?
    rm -rf "$T"
    return $rc
}

# D2.2-5 (T2.2): o arquivo passa no validate.py e tem as propriedades do contrato.
d225() {
    local T F rc
    T=$(mktemp -d) || return 1
    gen_ok "$T" || { rm -rf "$T"; return 1; }
    F="$T/sbom-application.cdx.json"
    python3 "$VALIDATE" "$F" >/dev/null 2>&1 || { rm -rf "$T"; return 1; }
    [ "$(jq -r .bomFormat "$F")" = "CycloneDX" ] || { rm -rf "$T"; return 1; }
    [ "$(jq -r .specVersion "$F")" = "1.5" ] || { rm -rf "$T"; return 1; }
    jq -e 'has("serialNumber")' "$F" >/dev/null 2>&1 && { rm -rf "$T"; return 1; }
    jq -e '.metadata | has("timestamp")' "$F" >/dev/null 2>&1 && { rm -rf "$T"; return 1; }
    rc=0
    rm -rf "$T"
    return $rc
}

# D2.2-6: o conjunto de componentes é o que o cargo tree resolve, sem a raiz;
# candle-core, candle-nn, candle-transformers e tokenizers presentes.
d226() {
    local T F SBOM_SET TREE_SET VERSION
    T=$(mktemp -d) || return 1
    gen_ok "$T" || { rm -rf "$T"; return 1; }
    F="$T/sbom-application.cdx.json"

    VERSION=$(grep -m1 '^version' "$REPO_ROOT/Cargo.toml" | sed 's/.*"\(.*\)".*/\1/')
    [ "$(jq -r .metadata.component.name "$F")" = "latent-lynx" ] \
        || { rm -rf "$T"; return 1; }
    [ "$(jq -r .metadata.component.version "$F")" = "$VERSION" ] \
        || { rm -rf "$T"; return 1; }

    # o pacote raiz não aparece em components
    jq -e --arg n "latent-lynx" '.components[] | select(.name == $n)' "$F" >/dev/null 2>&1 \
        && { rm -rf "$T"; return 1; }

    for crate in candle-core candle-nn candle-transformers tokenizers; do
        jq -e --arg n "$crate" '.components[] | select(.name == $n)' "$F" >/dev/null 2>&1 \
            || { rm -rf "$T"; return 1; }
    done

    SBOM_SET=$(jq -r '.components[] | .name + "@" + .version' "$F" | sort) \
        || { rm -rf "$T"; return 1; }
    TREE_SET=$(cargo tree --locked --offline --all-features --target all \
            -e normal,build --prefix none --format '{p}' 2>/dev/null \
        | sed -e 's/ (\*)$//' -e 's/ (proc-macro)$//' -e 's/ v/@/' \
        | grep -v '^latent-lynx@' | sort -u) \
        || { rm -rf "$T"; return 1; }
    [ "$SBOM_SET" = "$TREE_SET" ] || { rm -rf "$T"; return 1; }
    rm -rf "$T"
    return 0
}

# D2.2-7: licenças como a ferramenta lê dos manifests, sem invenção.
d227() {
    local T F
    T=$(mktemp -d) || return 1
    gen_ok "$T" || { rm -rf "$T"; return 1; }
    F="$T/sbom-application.cdx.json"
    # a licença do pacote raiz não tem id nem expression
    jq -e '.metadata.component.licenses[0].license | has("id") or has("expression")' "$F" \
        >/dev/null 2>&1 && { rm -rf "$T"; return 1; }
    # a do serde é a expressão do manifest dele
    jq -e '.components[] | select(.name == "serde") | .licenses[0].expression == "MIT OR Apache-2.0"' \
        "$F" >/dev/null 2>&1 || { rm -rf "$T"; return 1; }
    rm -rf "$T"
    return 0
}

# D2.2-8: components por name+version, dependencies por ref, dependsOn em ordem.
d228() {
    local T F
    T=$(mktemp -d) || return 1
    gen_ok "$T" || { rm -rf "$T"; return 1; }
    F="$T/sbom-application.cdx.json"
    jq -e '([.components[] | [.name, .version]] | sort) == [.components[] | [.name, .version]]' \
        "$F" >/dev/null 2>&1 || { rm -rf "$T"; return 1; }
    jq -e '([.dependencies[].ref] | sort) == [.dependencies[].ref]' \
        "$F" >/dev/null 2>&1 || { rm -rf "$T"; return 1; }
    jq -e 'all(.dependencies[]; ((.dependsOn // []) | sort) == (.dependsOn // []))' \
        "$F" >/dev/null 2>&1 || { rm -rf "$T"; return 1; }
    rm -rf "$T"
    return 0
}

# D2.2-9: CARGO_CYCLONEDX inexistente -> cargo_cyclonedx_missing, out-dir intacto;
# jq fora do PATH -> jq_missing.
d229() {
    local T OUT
    # variante 1: executável inexistente
    T=$(mktemp -d) || return 1
    mkdir -p "$T/o"
    OUT=$(CARGO_CYCLONEDX=/caminho/inexistente "$SBOM_GEN" --out-dir "$T/o" 2>&1)
    [ $? -eq 1 ] || { rm -rf "$T"; return 1; }
    echo "$OUT" | grep -q "cargo_cyclonedx_missing" || { rm -rf "$T"; return 1; }
    [ -z "$(ls -A "$T/o")" ] || { rm -rf "$T"; return 1; }
    rm -rf "$T"

    # variante 2: jq fora do PATH (bin dir com tudo menos jq)
    T=$(mktemp -d) || return 1
    mkdir -p "$T/bin" "$T/o"
    for d in /usr/bin /bin; do
        for f in "$d"/*; do
            ln -s "$f" "$T/bin/$(basename "$f")" 2>/dev/null
        done
    done
    rm -f "$T/bin/jq"
    OUT=$(PATH="$T/bin" "$SBOM_GEN" --out-dir "$T/o" 2>&1)
    [ $? -eq 1 ] || { rm -rf "$T"; return 1; }
    echo "$OUT" | grep -q "jq_missing" || { rm -rf "$T"; return 1; }
    [ -z "$(ls -A "$T/o")" ] || { rm -rf "$T"; return 1; }
    rm -rf "$T"
    return 0
}

# D2.2-10: ferramenta falsa 0.5.9 -> cargo_cyclonedx_version, nada escrito.
d2210() {
    local T OUT
    T=$(mktemp -d) || return 1
    cat > "$T/fake" <<'EOF'
#!/bin/sh
echo "cargo-cyclonedx 0.5.9"
exit 0
EOF
    chmod +x "$T/fake"
    mkdir -p "$T/o"
    OUT=$(CARGO_CYCLONEDX="$T/fake" "$SBOM_GEN" --out-dir "$T/o" 2>&1)
    [ $? -eq 1 ] || { rm -rf "$T"; return 1; }
    echo "$OUT" | grep -qF "cargo_cyclonedx_version: esperado 0.5.10, encontrado 0.5.9" \
        || { rm -rf "$T"; return 1; }
    [ -z "$(ls -A "$T/o")" ] || { rm -rf "$T"; return 1; }
    rm -rf "$T"
    return 0
}

# D2.2-11: lock desatualizado -> cargo_metadata_failed com a mensagem do cargo,
# o Cargo.lock da cópia não muda e nada é escrito no out-dir.
d2211() {
    local T OUT
    T=$(mktemp -d) || return 1
    fixture_copy crate-lock-stale "$T" || { rm -rf "$T"; return 1; }
    cp "$T/crate-lock-stale/Cargo.lock" "$T/lock-before"
    mkdir -p "$T/o"
    OUT=$("$SBOM_GEN" --manifest-path "$T/crate-lock-stale/Cargo.toml" --out-dir "$T/o" 2>&1)
    [ $? -eq 1 ] || { rm -rf "$T"; return 1; }
    echo "$OUT" | grep -q "cargo_metadata_failed: error:" || { rm -rf "$T"; return 1; }
    echo "$OUT" | grep -q -- "--locked" || { rm -rf "$T"; return 1; }
    cmp -s "$T/lock-before" "$T/crate-lock-stale/Cargo.lock" || { rm -rf "$T"; return 1; }
    [ -z "$(ls -A "$T/o")" ] || { rm -rf "$T"; return 1; }
    rm -rf "$T"
    return 0
}

# D2.2-12: uma falha deixa o sbom-application.cdx.json anterior idêntico, o
# out-dir com os mesmos arquivos e nenhum temporário em nenhum lugar.
# $1: código de falha (função de setup que roda a geração falha no out-dir).
d2212_one() {
    local T KNOWN OUT
    T=$(mktemp -d) || return 1
    mkdir -p "$T/o"
    KNOWN='conteudo-conhecido-do-gate'
    echo "$KNOWN" > "$T/o/sbom-application.cdx.json"
    "$1" "$T" >/dev/null 2>&1
    [ $? -eq 1 ] || { rm -rf "$T"; return 1; }
    [ "$(cat "$T/o/sbom-application.cdx.json")" = "$KNOWN" ] \
        || { rm -rf "$T"; return 1; }
    [ "$(ls -A "$T/o")" = "sbom-application.cdx.json" ] || { rm -rf "$T"; return 1; }
    # nenhum .json temporário na pasta do manifest (a cópia da fixture)
    [ -z "$(find "$T/manifest" -name '*.json' 2>/dev/null)" ] || { rm -rf "$T"; return 1; }
    rm -rf "$T"
    return 0
}

# setups de falha para o D2.2-12: ferramenta ausente, versão errada, lock velho.
d2212_missing_tool() {
    local T="$1"
    mkdir -p "$T/manifest"
    cp -r "$FIXTURES/crate-min" "$T/manifest/crate-min"
    CARGO_CYCLONEDX=/caminho/inexistente "$SBOM_GEN" \
        --manifest-path "$T/manifest/crate-min/Cargo.toml" --out-dir "$T/o"
}

d2212_wrong_version() {
    local T="$1"
    mkdir -p "$T/manifest"
    cp -r "$FIXTURES/crate-min" "$T/manifest/crate-min"
    cat > "$T/fake" <<'EOF'
#!/bin/sh
echo "cargo-cyclonedx 0.5.9"
exit 0
EOF
    chmod +x "$T/fake"
    CARGO_CYCLONEDX="$T/fake" "$SBOM_GEN" \
        --manifest-path "$T/manifest/crate-min/Cargo.toml" --out-dir "$T/o"
}

d2212_stale_lock() {
    local T="$1"
    mkdir -p "$T/manifest"
    cp -r "$FIXTURES/crate-lock-stale" "$T/manifest/crate-lock-stale"
    "$SBOM_GEN" --manifest-path "$T/manifest/crate-lock-stale/Cargo.toml" --out-dir "$T/o"
}

d2212() {
    d2212_one d2212_missing_tool && d2212_one d2212_wrong_version \
        && d2212_one d2212_stale_lock
}

# D2.2-13: a etapa "sbom scripts" do check-all só roda com cargo-cyclonedx e
# jsonschema; faltando um dos dois, entra em AUSENTES, nunca como OK.
d2213() {
    [ -f "$CHECK_ALL" ] || return 1
    grep -q '_need cargo-cyclonedx' "$CHECK_ALL" || return 1
    grep -q "jsonschema" "$CHECK_ALL" || return 1
    grep -q '"sbom scripts"' "$CHECK_ALL" || return 1
    return 0
}

# D2.2-15: a ferramenta passa na pré-checagem e sai 1 na geração, sem escrever
# nada -> cargo_cyclonedx_failed, out-dir intacto, nenhum temporário.
d2215() {
    local T OUT
    T=$(mktemp -d) || return 1
    mkdir -p "$T/manifest"
    cp -r "$FIXTURES/crate-min" "$T/manifest/crate-min"
    cat > "$T/fake" <<'EOF'
#!/bin/sh
if [ "$1" = "cyclonedx" ] && [ "$2" = "--version" ]; then
    echo "cargo-cyclonedx 0.5.10"
    exit 0
fi
exit 1
EOF
    chmod +x "$T/fake"
    mkdir -p "$T/o"
    echo 'conteudo-conhecido-do-gate' > "$T/o/sbom-application.cdx.json"
    OUT=$(CARGO_CYCLONEDX="$T/fake" "$SBOM_GEN" \
        --manifest-path "$T/manifest/crate-min/Cargo.toml" --out-dir "$T/o" 2>&1)
    [ $? -eq 1 ] || { rm -rf "$T"; return 1; }
    echo "$OUT" | grep -q "cargo_cyclonedx_failed" || { rm -rf "$T"; return 1; }
    [ "$(cat "$T/o/sbom-application.cdx.json")" = "conteudo-conhecido-do-gate" ] \
        || { rm -rf "$T"; return 1; }
    [ "$(ls -A "$T/o")" = "sbom-application.cdx.json" ] || { rm -rf "$T"; return 1; }
    [ -z "$(find "$T/manifest/crate-min" -name '*.json' 2>/dev/null)" ] || { rm -rf "$T"; return 1; }
    rm -rf "$T"
    return 0
}

# D2.2-16: a ferramenta falsa escreve um <nome>.json inválido ao lado do
# Cargo.toml e sai 0 -> normalize_failed, out-dir intacto, o inválido apagado.
d2216() {
    local T OUT
    T=$(mktemp -d) || return 1
    mkdir -p "$T/manifest"
    cp -r "$FIXTURES/crate-min" "$T/manifest/crate-min"
    cat > "$T/fake" <<'EOF'
#!/bin/sh
if [ "$1" = "cyclonedx" ] && [ "$2" = "--version" ]; then
    echo "cargo-cyclonedx 0.5.10"
    exit 0
fi
prev=""
for arg in "$@"; do
    if [ "$prev" = "--manifest-path" ]; then MANIFEST="$arg"; fi
    if [ "$prev" = "--override-filename" ]; then OUTNAME="$arg"; fi
    prev="$arg"
done
DIR=$(dirname "$MANIFEST")
printf '{não é json' > "$DIR/$OUTNAME.json"
exit 0
EOF
    chmod +x "$T/fake"
    mkdir -p "$T/o"
    echo 'conteudo-conhecido-do-gate' > "$T/o/sbom-application.cdx.json"
    OUT=$(CARGO_CYCLONEDX="$T/fake" "$SBOM_GEN" \
        --manifest-path "$T/manifest/crate-min/Cargo.toml" --out-dir "$T/o" 2>&1)
    [ $? -eq 1 ] || { rm -rf "$T"; return 1; }
    echo "$OUT" | grep -q "normalize_failed" || { rm -rf "$T"; return 1; }
    [ "$(cat "$T/o/sbom-application.cdx.json")" = "conteudo-conhecido-do-gate" ] \
        || { rm -rf "$T"; return 1; }
    [ "$(ls -A "$T/o")" = "sbom-application.cdx.json" ] || { rm -rf "$T"; return 1; }
    # o <nome>.json inválido não existe mais ao lado do Cargo.toml
    [ -z "$(find "$T/manifest/crate-min" -name '*.json' 2>/dev/null)" ] || { rm -rf "$T"; return 1; }
    rm -rf "$T"
    return 0
}

run_test() {
    local name="$1"
    shift
    echo "--- $name"
    if "$@" >/dev/null 2>&1; then
        echo "    OK"
        ((PASS++))
    else
        echo "    FALHOU"
        ((FAIL++))
    fi
}

run_test_stderr() {
    local name="$1"
    local expected_stderr="$2"
    shift 2
    echo "--- $name"
    local out
    out=$("$@" 2>&1)
    local exit_code=$?
    if [ $exit_code -eq 1 ] && echo "$out" | grep -q "$expected_stderr"; then
        echo "    OK"
        ((PASS++))
    else
        echo "    FALHOU (exit=$exit_code, esperado stderr contendo '$expected_stderr', got: $out)"
        ((FAIL++))
    fi
}

# Captura a saída em $1 (nome da variável) e o exit em $? — para testes stderr.
capture() {
    local var="$1"
    shift
    local out
    out=$("$@" 2>&1)
    local rc=$?
    printf -v "$var" '%s' "$out"
    return $rc
}

# Prepara um diretório de trabalho com uma cópia da fixture: mktemp -d,
# copia crate-min (ou crate-lock-stale) e devolve o caminho. Nada roda na
# fixture versionada.
fixture_copy() {
    local fixture="$1" dest="$2"
    mkdir -p "$dest"
    cp -r "$FIXTURES/$fixture" "$dest/$fixture"
}

# Roda a ferramenta direto (sem o script), como o D2.2-1 pede.
# $1: manifest-path; $2: diretório de trabalho (o override vai nele);
# $3: nome base do arquivo de saída; $4: flags extras ("" ou --all-features ...).
tool_run() {
    local manifest="$1" workdir="$2" outname="$3" extra="$4"
    local -a ex
    read -r -a ex <<<"$extra"
    (
        cd "$workdir" || exit 1
        SOURCE_DATE_EPOCH=0 CARGO_NET_OFFLINE=true \
            cargo-cyclonedx cyclonedx \
            --manifest-path "$manifest" \
            --format json --spec-version 1.5 \
            "${ex[@]}" \
            --override-filename "$outname" -q
    )
}

# D2.2-1: premissas, no crate-min e no repositório.
premise_d221() {
    local T F
    T=$(mktemp -d) || return 1
    fixture_copy crate-min "$T" || { rm -rf "$T"; return 1; }

    F="$T/crate-min/x.json"
    tool_run "$T/crate-min/Cargo.toml" "$T" x "--all-features --target all" \
        || { rm -rf "$T"; return 1; }

    # sai como x.json ao lado do Cargo.toml
    [ -f "$F" ] || { rm -rf "$T"; return 1; }
    # sem serialNumber, com metadata.timestamp
    jq -e 'has("serialNumber")' "$F" >/dev/null 2>&1 && { rm -rf "$T"; return 1; }
    jq -e '.metadata.timestamp' "$F" >/dev/null 2>&1 || { rm -rf "$T"; return 1; }
    # bom-ref do pacote raiz contém o diretório
    jq -r '.metadata.component."bom-ref"' "$F" | grep -qF "$T" || { rm -rf "$T"; return 1; }
    # metadata.tools cita 0.5.10
    jq -r '.. | strings' "$F" | grep -qF "0.5.10" || { rm -rf "$T"; return 1; }
    # licença do raiz: name "Unknown", texto anexado, sem id nem expression
    jq -e '.metadata.component.licenses[0].license.name == "Unknown"' "$F" >/dev/null 2>&1 \
        || { rm -rf "$T"; return 1; }
    jq -e '(.metadata.component.licenses[0].license.text.content | length) > 0' "$F" >/dev/null 2>&1 \
        || { rm -rf "$T"; return 1; }
    jq -e '.metadata.component.licenses[0].license | has("id") or has("expression")' "$F" >/dev/null 2>&1 \
        && { rm -rf "$T"; return 1; }

    # bom-ref == resolve.root do cargo metadata --locked --offline --all-features
    local ROOT BOMREF
    ROOT=$(cargo metadata --locked --offline --format-version 1 --all-features \
        --manifest-path "$T/crate-min/Cargo.toml" 2>/dev/null | jq -r '.resolve.root') \
        || { rm -rf "$T"; return 1; }
    BOMREF=$(jq -r '.metadata.component."bom-ref"' "$F")
    [ "$ROOT" = "$BOMREF" ] || { rm -rf "$T"; return 1; }
    # pasta com o nome do pacote: termina em #0.1.0
    case "$BOMREF" in *'#0.1.0') ;; *) rm -rf "$T"; return 1 ;; esac
    rm -rf "$T"

    # pasta com outro nome: termina em #crate-min@0.1.0
    T=$(mktemp -d) || return 1
    fixture_copy crate-min "$T" || { rm -rf "$T"; return 1; }
    mv "$T/crate-min" "$T/outro"
    F="$T/outro/x.json"
    tool_run "$T/outro/Cargo.toml" "$T" x "--all-features --target all" \
        || { rm -rf "$T"; return 1; }
    BOMREF=$(jq -r '.metadata.component."bom-ref"' "$F")
    case "$BOMREF" in *'#crate-min@0.1.0') ;; *) rm -rf "$T"; return 1 ;; esac
    rm -rf "$T"

    # repositório: com --all-features --target all e CARGO_NET_OFFLINE=true,
    # candle-core e tokenizers aparecem; sem --all-features, não aparecem.
    F="$REPO_ROOT/sbom-premise-probe.json"
    tool_run "$REPO_ROOT/Cargo.toml" "$REPO_ROOT" sbom-premise-probe "--all-features --target all" \
        || return 1
    [ -f "$F" ] || return 1
    jq -e '.components[] | select(.name == "candle-core")' "$F" >/dev/null 2>&1 \
        || { rm -f "$F"; return 1; }
    jq -e '.components[] | select(.name == "tokenizers")' "$F" >/dev/null 2>&1 \
        || { rm -f "$F"; return 1; }
    rm -f "$F"
    tool_run "$REPO_ROOT/Cargo.toml" "$REPO_ROOT" sbom-premise-probe "--target all" \
        || return 1
    [ -f "$F" ] || return 1
    jq -e '.components[] | select(.name == "candle-core")' "$F" >/dev/null 2>&1 \
        && { rm -f "$F"; return 1; }
    rm -f "$F"
    return 0
}

# ===== execução =====

run_test "D2.2-1: premissas (ferramenta direta, crate-min e repositório)" premise_d221
run_test "D2.2-2: T2.1 — duas execuções idênticas" d222
run_test "D2.2-3: ambiente herdado não muda o arquivo" d223
run_test "D2.2-4: nome da pasta e symlink não mudam o arquivo" d224
run_test "D2.2-17: --manifest-path relativo à pasta de quem chama" d2217
run_test "D2.2-5: T2.2 — válido no schema 1.5, sem serialNumber nem timestamp" d225
run_test "D2.2-6: components == cargo tree (201=201)" d226
run_test "D2.2-7: licenças do manifest, sem invenção" d227
run_test "D2.2-8: ordenação de components, dependencies e dependsOn" d228
run_test "D2.2-9: cargo-cyclonedx ausente e jq ausente" d229
run_test "D2.2-10: versão errada 0.5.9" d2210
run_test "D2.2-11: Cargo.lock desatualizado" d2211
run_test "D2.2-12: falha preserva o out-dir e não deixa temporário" d2212
run_test "D2.2-13: etapa sbom scripts no check-all com _need" d2213
run_test "D2.2-15: ferramenta falha depois da pré-checagem" d2215
run_test "D2.2-16: normalização falha com arquivo lateral já escrito" d2216

echo
echo "=== Resultado: $PASS passaram, $FAIL falharam ==="
[ $FAIL -eq 0 ]
