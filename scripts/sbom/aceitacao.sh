#!/usr/bin/env bash
# aceitacao.sh — aceitação de caixa-preta dos SBOMs (M2.2: A2.2-1 a A2.2-5;
# M2.3: A2.3-1 a A2.3-4).
# Rodada à mão contra o SHA do PR do dev, fora do check-all (docs/desenho/M2.2.md
# e M2.3.md).
# Exit 0 se todos os casos passam, 1 se algum falha. Pré-condição ausente é falha.
# Requer: cargo-cyclonedx 0.5.10, jq, python3 com jsonschema e referencing, git.
# Antes: cargo fetch --locked (o gerador roda offline).
# O A2.3-3 compila o binário candle de release (minutos na primeira vez).

set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT" || exit 1
GEN="$ROOT/scripts/generate-sbom.sh"
SCHEMAS="$ROOT/scripts/sbom/schema"
APP=sbom-application.cdx.json
RUNTIME=sbom-runtime.cdx.json
TARGET=x86_64-unknown-linux-gnu

TMP="$(mktemp -d)" || exit 1
trap 'rm -rf "$TMP"' EXIT

PASS=0
FAIL=0

# erro <motivo>: registra o motivo e devolve 1.
erro() { echo "    $*"; return 1; }

run_case() {
    local id="$1" fn="$2"
    if "$fn" >"$TMP/$id.log" 2>&1; then
        echo "PASSOU $id"; PASS=$((PASS + 1))
    else
        echo "FALHOU $id"; tail -n 15 "$TMP/$id.log"; FAIL=$((FAIL + 1))
    fi
}

# versionado <nome>: copia para $TMP o arquivo sbom/<nome> como está no git.
versionado() {
    git show ":sbom/$1" >"$TMP/versionado-$1" 2>/dev/null ||
        erro "sbom/$1 não está versionado"
}

# gerar <dir novo>: modo normal do gerador; exit 0 e stdout vazio.
gerar() {
    [ -f "$GEN" ] || { erro "scripts/generate-sbom.sh não existe"; return 1; }
    mkdir -p "$1" || return 1
    bash "$GEN" --out-dir "$1" >"$TMP/stdout" 2>"$TMP/stderr" ||
        { erro "gerador falhou: $(tail -n 3 "$TMP/stderr")"; return 1; }
    [ ! -s "$TMP/stdout" ] || erro "o stdout do gerador não está vazio"
}

iguais() { cmp "$1" "$2" || erro "arquivos diferentes: $1 e $2"; }

# schema_valido <arquivo>: validador próprio do QA, sem rede, sobre os schemas
# copiados no repositório, conferidos com os da tag 1.5 do CycloneDX/specification.
# Inclui o controle negativo: campo a mais e licença fora da lista SPDX são recusados.
schema_valido() {
    (cd "$SCHEMAS" 2>/dev/null && sha256sum --quiet -c - <<'EOF'
067f7824b08653839ea050ae9e09ca48375eadc2652b0e2a299476e7db90335b  bom-1.5.schema.json
4f6e2b05c05d26a4f2dc5879fbc2fca94b0a28db46289d0c51345621b71cfbfc  spdx.schema.json
8bae002c25e723db7ee1f26afde680ae1a2b1a8f6b4b4b0fd65dc3becb090aae  jsf-0.82.schema.json
EOF
    ) || { erro "schemas 1.5 ausentes ou diferentes dos da tag 1.5 em scripts/sbom/schema/"; return 1; }
    python3 -I - "$SCHEMAS" "$1" <<'EOF'
import copy, json, pathlib, sys
from jsonschema import Draft7Validator
from referencing import Registry, Resource

d = pathlib.Path(sys.argv[1])
schemas = {n: json.loads((d / n).read_text()) for n in
           ("bom-1.5.schema.json", "spdx.schema.json", "jsf-0.82.schema.json")}
registry = Registry().with_resources(
    (s["$id"], Resource.from_contents(s)) for s in schemas.values())
validator = Draft7Validator(schemas["bom-1.5.schema.json"], registry=registry)
doc = json.loads(pathlib.Path(sys.argv[2]).read_text())
for e in validator.iter_errors(doc):
    sys.exit(f"inválido em {list(e.absolute_path)}: {e.message[:200]}")
if doc.get("bomFormat") != "CycloneDX" or doc.get("specVersion") != "1.5":
    sys.exit("bomFormat/specVersion errados")
extra = copy.deepcopy(doc)
extra["campo_a_mais"] = 1
lic = copy.deepcopy(doc)
lic["metadata"]["component"]["licenses"] = [{"license": {"id": "nao-e-spdx"}}]
if validator.is_valid(extra) or validator.is_valid(lic):
    sys.exit("controle negativo: o validador aceitou um documento inválido")
EOF
}

# foto do sbom/ versionado: nomes e conteúdo.
foto_sbom() { find sbom -type f -exec sha256sum {} + 2>/dev/null | sort; }

# --- M2.2 -------------------------------------------------------------------

a2_2_1() {
    gerar "$TMP/a1-um" && gerar "$TMP/a1-dois" &&
        iguais "$TMP/a1-um/$APP" "$TMP/a1-dois/$APP"
}

a2_2_2() {
    versionado "$APP" && gerar "$TMP/a2" &&
        iguais "$TMP/a2/$APP" "$TMP/versionado-$APP"
}

a2_2_3() {
    versionado "$APP" && schema_valido "$TMP/versionado-$APP"
}

a2_2_4() {
    versionado "$APP" || return 1
    python3 -I - "$TMP/versionado-$APP" "$ROOT" <<'EOF'
import json, sys, urllib.parse

doc = json.load(open(sys.argv[1]))
raiz = sys.argv[2]
falhas = []

def textos(x):
    if isinstance(x, dict):
        for v in x.values():
            yield from textos(v)
    elif isinstance(x, list):
        for v in x:
            yield from textos(v)
    elif isinstance(x, str):
        yield x

nomes = {c["name"] for c in doc.get("components", [])}
for n in ("candle-core", "candle-nn", "candle-transformers", "tokenizers"):
    if n not in nomes:
        falhas.append(f"falta o crate {n}")
for s in textos(doc):
    u = urllib.parse.unquote(s)  # também o caminho percent-encoded
    if any(p in u for p in (raiz, "/home/", "/tmp/", "/Users/", "file:///")):
        falhas.append(f"caminho absoluto: {u[:120]}")
if "serialNumber" in doc:
    falhas.append("tem serialNumber")
if "timestamp" in doc.get("metadata", {}):
    falhas.append("tem metadata.timestamp")
comp = doc.get("metadata", {}).get("component", {})
if comp.get("name") != "latent-lynx":
    falhas.append("metadata.component não é o latent-lynx")
lics = comp.get("licenses", [])
if not lics:
    falhas.append("o latent-lynx está sem licença")
for l in lics:
    if "expression" in l or "id" in l.get("license", {}):
        falhas.append(f"licença do latent-lynx virou identificador SPDX: {str(l)[:80]}")
if falhas:
    sys.exit("\n".join(falhas[:10]))
EOF
}

# recusa <CARGO_CYCLONEDX> <texto esperado no stderr>: modo normal no sbom/ padrão.
recusa() {
    local antes rc
    antes="$(foto_sbom)"
    CARGO_CYCLONEDX="$1" bash "$GEN" >"$TMP/stdout" 2>"$TMP/stderr"
    rc=$?
    [ "$rc" -eq 1 ] || { erro "exit $rc, esperado 1: $(tail -n 3 "$TMP/stderr")"; return 1; }
    grep -qF -- "$2" "$TMP/stderr" || { erro "stderr sem '$2': $(cat "$TMP/stderr")"; return 1; }
    [ "$(foto_sbom)" = "$antes" ] || erro "o sbom/ versionado mudou numa execução que falhou"
}

a2_2_5() {
    versionado "$APP" || return 1
    [ -f "$GEN" ] || { erro "scripts/generate-sbom.sh não existe"; return 1; }
    printf '#!/bin/sh\necho "cargo-cyclonedx 0.5.9"\n' >"$TMP/cyclonedx-velho"
    chmod +x "$TMP/cyclonedx-velho"
    recusa "$TMP/nao-existe" "generate-sbom: fatal: cargo_cyclonedx_missing" &&
        grep -qF "0.5.10" "$TMP/stderr" &&
        recusa "$TMP/cyclonedx-velho" \
            "generate-sbom: fatal: cargo_cyclonedx_version: esperado 0.5.10, encontrado 0.5.9"
}

# --- M2.3 -------------------------------------------------------------------

versao() {
    cargo metadata --no-deps --offline --format-version 1 | jq -r '.packages[0].version'
}

# O documento inteiro do contrato (docs/desenho/M2.3.md, "O documento"): assim,
# não há digest, mock, pesos, componentes nem outro campo.
a2_3_1() {
    versionado "$RUNTIME" && schema_valido "$TMP/versionado-$RUNTIME" || return 1
    local v
    v="$(versao)" && [ -n "$v" ] || { erro "sem a versão do Cargo.toml"; return 1; }
    jq -S --indent 2 -n --arg v "$v" --arg t "$TARGET" '{
        bomFormat: "CycloneDX", specVersion: "1.5", version: 1,
        metadata: {component: {
            type: "application", name: "latent-lynx", version: $v,
            "bom-ref": ("latent-lynx@" + $v),
            properties: [
                {name: "cdx:rustc:sbom:target:triple", value: $t},
                {name: "latent-lynx:cargo:features", value: "candle"}]}}}' \
        >"$TMP/contrato.json" || return 1
    diff "$TMP/contrato.json" "$TMP/versionado-$RUNTIME" ||
        erro "o sbom-runtime versionado difere do documento do contrato"
}

a2_3_2() {
    versionado "$RUNTIME" && gerar "$TMP/b2" &&
        iguais "$TMP/b2/$RUNTIME" "$TMP/versionado-$RUNTIME"
}

sha() { sha256sum "$1" | cut -d' ' -f1; }

a2_3_3() {
    [ -f "$GEN" ] || { erro "scripts/generate-sbom.sh não existe"; return 1; }
    versionado "$RUNTIME" || return 1
    local v bin digest pacote
    cargo build --release --locked --features candle --target "$TARGET" --quiet ||
        { erro "o build candle de release falhou"; return 1; }
    bin="${CARGO_TARGET_DIR:-$ROOT/target}/$TARGET/release/latent-lynx"
    bash "$GEN" --release-binary "$bin" --output "$TMP/release.cdx.json" >"$TMP/stdout" ||
        { erro "o modo de release falhou"; return 1; }
    [ ! -s "$TMP/stdout" ] || { erro "o stdout do gerador não está vazio"; return 1; }
    schema_valido "$TMP/release.cdx.json" || return 1
    digest="$(jq -r '.metadata.component.hashes | if length == 1 and .[0].alg == "SHA-256"
        then .[0].content else "" end' "$TMP/release.cdx.json")"
    [ "$digest" = "$(sha "$bin")" ] ||
        { erro "digest do SBOM '$digest' difere do binário $(sha "$bin")"; return 1; }
    jq -S --indent 2 'del(.metadata.component.hashes)' "$TMP/release.cdx.json" >"$TMP/sem-hash.json"
    iguais "$TMP/sem-hash.json" "$TMP/versionado-$RUNTIME" || return 1

    v="$(versao)"
    scripts/release/package.sh "v$v" "$TARGET" "$bin" "$TMP/dist" ||
        { erro "package.sh falhou"; return 1; }
    pacote="latent-lynx-$v-$TARGET"
    tar -xzf "$TMP/dist/$pacote.tar.gz" -C "$TMP/dist" || return 1
    [ "$(sha "$TMP/dist/$pacote/latent-lynx")" = "$digest" ] ||
        { erro "o binário do pacote tem outro SHA-256"; return 1; }

    cp "$bin" "$TMP/adulterado" && printf 'x' >>"$TMP/adulterado" || return 1
    [ "$(sha "$TMP/adulterado")" != "$digest" ] || erro "binário adulterado confere com o SBOM"
}

# Mecânico: as partes exigidas estão lá, e toda linha que fala em atestado é uma
# negação ou remete ao futuro. O sentido do texto o revisor confere lendo.
a2_3_4() {
    local doc=docs/ops/SBOM.md termo
    [ -f "$doc" ] || { erro "$doc não existe"; return 1; }
    for termo in 'cont[eê]iner' 'imagem' 'syft' 'pesos' 'sha256sum' 'hashes' \
        'sbom-runtime\.cdx\.json' 'sbom-application\.cdx\.json'; do
        grep -qiE "$termo" "$doc" || { erro "$doc não cita '$termo'"; return 1; }
    done
    if grep -iE 'atest|attest' "$doc" | grep -viE 'não|nem |sem |ainda|futur|M2\.4'; then
        erro "as linhas acima falam em atestado sem negar"
    fi
}

run_case A2.2-1 a2_2_1
run_case A2.2-2 a2_2_2
run_case A2.2-3 a2_2_3
run_case A2.2-4 a2_2_4
run_case A2.2-5 a2_2_5
run_case A2.3-1 a2_3_1
run_case A2.3-2 a2_3_2
run_case A2.3-3 a2_3_3
run_case A2.3-4 a2_3_4

echo "aceitacao sbom: $PASS passaram, $FAIL falharam"
[ "$FAIL" -eq 0 ]
