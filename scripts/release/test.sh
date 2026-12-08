#!/usr/bin/env bash
# test.sh — roda testes dos scripts de release (D1.2-3 a D1.2-12)
# Exit 0 se todos passam, 1 se algum falha

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

CHECK_TAG="$SCRIPT_DIR/check-tag.sh"
NOTES="$SCRIPT_DIR/notes.sh"
PACKAGE="$SCRIPT_DIR/package.sh"
SMOKE="$SCRIPT_DIR/smoke.sh"

PASS=0
FAIL=0

# check_pinning: verifica se todos os uses: têm pin SHA de 40 chars
check_pinning() {
    local file="$1"
    if grep -n "uses:" "$file" | grep -v "@[a-f0-9]\{40\}" | grep -v "^#" | grep -v "^\s*#" | grep -q .; then
        return 1
    fi
    return 0
}
export -f check_pinning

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

# D1.2-3: tag final válida (usa CHANGELOG fixo com data)
TMP_CHANGELOG_FIXTURE=$(mktemp)
cat > "$TMP_CHANGELOG_FIXTURE" <<'EOF'
# Changelog
## [0.1.0] - 2026-12-10
### Added
- Retrieval local
EOF
run_test "D1.2-3: tag v0.1.0 válida" \
    "$CHECK_TAG" "v0.1.0" "0.1.0" "$TMP_CHANGELOG_FIXTURE"
rm -f "$TMP_CHANGELOG_FIXTURE"

# D1.2-4: rc válida (não exige data no CHANGELOG)
run_test "D1.2-4: tag v0.1.0-rc.1 válida" \
    "$CHECK_TAG" "v0.1.0-rc.1" "0.1.0" "$REPO_ROOT/CHANGELOG.md"

# D1.2-5: tags inválidas -> bad_tag_format
for bad_tag in "0.1.0" "v0.1" "v0.1.0-beta" "v0.1.0-rc." "v0.1.0-rc.01" "v0.1.0+meta" "v01.0.0" "V0.1.0" ""; do
    run_test_stderr "D1.2-5: bad_tag_format '$bad_tag'" "bad_tag_format" \
        "$CHECK_TAG" "$bad_tag" "0.1.0" "$REPO_ROOT/CHANGELOG.md"
done

# D1.2-6: version_mismatch
run_test_stderr "D1.2-6: version_mismatch v0.2.0 vs 0.1.0" "version_mismatch" \
    "$CHECK_TAG" "v0.2.0" "0.1.0" "$REPO_ROOT/CHANGELOG.md"
run_test_stderr "D1.2-6: version_mismatch v0.2.0-rc.1 vs 0.1.0" "version_mismatch" \
    "$CHECK_TAG" "v0.2.0-rc.1" "0.1.0" "$REPO_ROOT/CHANGELOG.md"

# D1.2-7: changelog missing/undated
TMP_CHANGELOG=$(mktemp)
cat > "$TMP_CHANGELOG" <<'EOF'
# Changelog
## [0.2.0] - 2026-01-01
### Added
- foo
EOF
run_test_stderr "D1.2-7: changelog_missing_section" "changelog_missing_section" \
    "$CHECK_TAG" "v0.1.0" "0.1.0" "$TMP_CHANGELOG"

# For changelog_undated, use a CHANGELOG with Unreleased
TMP_CHANGELOG2=$(mktemp)
cat > "$TMP_CHANGELOG2" <<'EOF'
# Changelog
## [0.1.0] - Unreleased
### Added
- foo
EOF
run_test_stderr "D1.2-7: changelog_undated" "changelog_undated" \
    "$CHECK_TAG" "v0.1.0" "0.1.0" "$TMP_CHANGELOG2"
# Títulos sem data AAAA-MM-DD também são recusados (TBD, vazio, texto livre)
for titulo in "TBD" "" "amanhã" "Unreleased (draft)"; do
    TMP_CL=$(mktemp)
    printf '# Changelog\n## [0.1.0] - %s\n### Added\n- foo\n' "$titulo" > "$TMP_CL"
    run_test_stderr "D1.2-7: changelog_undated ('$titulo')" "changelog_undated" \
        "$CHECK_TAG" "v0.1.0" "0.1.0" "$TMP_CL"
    rm -f "$TMP_CL"
done
# O ponto da versão é literal: [0x1y0] não vale como 0.1.0
TMP_CL=$(mktemp)
printf '# Changelog\n## [0x1y0] - 2026-12-08\n### Added\n- foo\n' > "$TMP_CL"
run_test_stderr "D1.2-7: versão com ponto literal" "changelog_missing_section" \
    "$CHECK_TAG" "v0.1.0" "0.1.0" "$TMP_CL"
rm -f "$TMP_CL"
rm -f "$TMP_CHANGELOG" "$TMP_CHANGELOG2"

# D1.2-8: notes.sh
run_test "D1.2-8: notes.sh v0.1.0-rc.1 (pré-versão)" \
    bash -c "\"$NOTES\" v0.1.0-rc.1 \"$REPO_ROOT/CHANGELOG.md\" | grep -q 'Pré-versão de teste'"
run_test "D1.2-8: notes.sh v0.1.0 (tag final)" \
    bash -c "\"$NOTES\" v0.1.0 \"$REPO_ROOT/CHANGELOG.md\" | grep -q 'Retrieval local'"

# D1.2-9: package.sh
# Use a path that does NOT exist yet (contract: package.sh creates it)
TMP_OUT_BASE=$(mktemp -d -p /tmp latent_lynx_test_XXXXXX)
TMP_OUT="${TMP_OUT_BASE}/output"
TMP_BIN=$(mktemp)
echo '#!/bin/sh' > "$TMP_BIN"
echo 'echo "latent-lynx 9.9.9"' >> "$TMP_BIN"
chmod +x "$TMP_BIN"

run_test "D1.2-9: package.sh cria pacote e SHA256SUMS" \
    bash -c "\"$PACKAGE\" v0.1.0-rc.1 x86_64-unknown-linux-gnu \"$TMP_BIN\" \"$TMP_OUT\" && [ -f \"$TMP_OUT/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz\" ] && [ -f \"$TMP_OUT/SHA256SUMS\" ] && tar -tzf \"$TMP_OUT/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz\" | sort | grep -qx 'latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu/latent-lynx' && tar -tzf \"$TMP_OUT/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz\" | sort | grep -qx 'latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu/LICENSE' && tar -tzf \"$TMP_OUT/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz\" | sort | grep -qx 'latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu/README.md' && tar -tzf \"$TMP_OUT/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz\" | sort | grep -qx 'latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu/CHANGELOG.md' && tar -tzf \"$TMP_OUT/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz\" | sort | grep -qx 'latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu/models/README.md'"

# D1.2-9b: SHA256SUMS must contain bare tarball name and verify in fresh dir
# (Verifies artifacts created by D1.2-9, does not call package.sh again)
verify_sha256sums_bare() {
    local tmp_out="$1"
    # Check SHA256SUMS contains bare name (not absolute path) - artifacts from D1.2-9
    grep -q '^[a-f0-9]\{64\}  latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz$' "$tmp_out/SHA256SUMS" || return 1
    # Copy to fresh dir and verify there
    local verify_dir
    verify_dir=$(mktemp -d) || return 1
    cp "$tmp_out/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz" "$verify_dir/" || return 1
    cp "$tmp_out/SHA256SUMS" "$verify_dir/" || return 1
    (cd "$verify_dir" && sha256sum -c SHA256SUMS) || return 1
    # Check binary mode 0755 (use -p to preserve permissions when extracting)
    tar -xzpf "$verify_dir/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz" -C "$verify_dir" || return 1
    [ -x "$verify_dir/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu/latent-lynx" ] || return 1
    stat -c '%a' "$verify_dir/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu/latent-lynx" | grep -q '^755$' || return 1
    # Check exact file list (5 files)
    tar -tzf "$verify_dir/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz" | sort | grep -qx 'latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu/latent-lynx' || return 1
    tar -tzf "$verify_dir/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz" | sort | grep -qx 'latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu/LICENSE' || return 1
    tar -tzf "$verify_dir/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz" | sort | grep -qx 'latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu/README.md' || return 1
    tar -tzf "$verify_dir/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz" | sort | grep -qx 'latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu/CHANGELOG.md' || return 1
    tar -tzf "$verify_dir/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz" | sort | grep -qx 'latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu/models/README.md' || return 1
    # Count total files in tarball (should be 5 files, not counting directories)
    local file_count
    file_count=$(tar -tzf "$verify_dir/latent-lynx-0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz" | grep -c -v "/$") || return 1
    [ "$file_count" -eq 5 ] || return 1
    rm -rf "$verify_dir"
    return 0
}

run_test "D1.2-9b: SHA256SUMS has bare name and verifies in fresh dir" \
    verify_sha256sums_bare "$TMP_OUT"

# D1.2-10: package.sh falha com binário inexistente ou dir_saida JÁ EXISTE
# Test with non-existent binary - the script should exit 1
TMP_OUT2=$(mktemp -d -p /tmp latent_lynx_test_XXXXXX)
run_test "D1.2-10: package.sh falha com binário inexistente" \
    bash -c "! \"$PACKAGE\" v0.1.0-rc.1 x86_64-unknown-linux-gnu /nao/existe \"$TMP_OUT2\" 2>&1"

# Test with EXISTING output dir - the script should exit 1 (contract: fail if dir exists)
TMP_OUT3=$(mktemp -d -p /tmp latent_lynx_test_XXXXXX)
run_test "D1.2-10: package.sh falha se dir_saida já existe" \
    bash -c "! \"$PACKAGE\" v0.1.0-rc.1 x86_64-unknown-linux-gnu \"$TMP_BIN\" \"$TMP_OUT3\" 2>&1"

# D1.2-10b: package.sh falha (exit != 0) quando um cp do pacote falha de verdade.
# Um cp falso no PATH sai com 1; binário e diretório de saída são válidos, então só
# o set -e do package.sh faz o script parar (tirar o -e deixa este teste vermelho).
TMP_BASE4=$(mktemp -d)
mkdir "$TMP_BASE4/fakebin"
printf '#!/bin/sh\nexit 1\n' > "$TMP_BASE4/fakebin/cp"
chmod +x "$TMP_BASE4/fakebin/cp"
run_test "D1.2-10b: package.sh falha quando cp falha" \
    bash -c "! PATH=\"$TMP_BASE4/fakebin:\$PATH\" \"$PACKAGE\" v0.1.0-rc.1 x86_64-unknown-linux-gnu \"$TMP_BIN\" \"$TMP_BASE4/out\" >/dev/null 2>&1 && [ ! -f \"$TMP_BASE4/out/SHA256SUMS\" ]"
rm -rf "$TMP_BASE4"
# D1.2-10c: tag inválida não deixa o diretório de saída criado
TMP_BASE5=$(mktemp -d)
run_test "D1.2-10c: tag inválida não cria o diretório de saída" \
    bash -c "! \"$PACKAGE\" vBAD x86_64-unknown-linux-gnu \"$TMP_BIN\" \"$TMP_BASE5/out\" >/dev/null 2>&1 && [ ! -e \"$TMP_BASE5/out\" ]"
rm -rf "$TMP_BASE5"

rm -rf "$TMP_OUT_BASE" "$TMP_OUT2" "$TMP_OUT3" "$TMP_BIN"

# D1.2-11: smoke.sh
# 11a: binário falso com versão errada
TMP_BIN=$(mktemp)
echo '#!/bin/sh' > "$TMP_BIN"
echo 'echo "latent-lynx 9.9.9"' >> "$TMP_BIN"
chmod +x "$TMP_BIN"
run_test_stderr "D1.2-11a: smoke.sh falha com versão errada" "version mismatch" \
    "$SMOKE" "$TMP_BIN" "0.1.0"

# 11b: binário sem candle (build padrão)
# O binário padrão não tem a feature candle, então --embedder candle falha com "requires building"
TMP_BIN_DEFAULT=$(mktemp)
cat > "$TMP_BIN_DEFAULT" <<'EOF'
#!/bin/sh
if [ "$1" = "--version" ]; then
    echo "latent-lynx 0.1.0"
    exit 0
fi
if [ "$1" = "--embedder" ] && [ "$2" = "candle" ]; then
    echo "lynx: fatal: embedder=candle requires building with \`--features candle\` (see models/README.md)" >&2
    exit 1
fi
exit 0
EOF
chmod +x "$TMP_BIN_DEFAULT"
run_test_stderr "D1.2-11b: smoke.sh falha sem feature candle" "feature.*candle" \
    "$SMOKE" "$TMP_BIN_DEFAULT" "0.1.0"

# 11c: binário real com candle (usa o binário recém-construído do repo)
REAL_BIN="$REPO_ROOT/target/release/latent-lynx"
if [ -x "$REAL_BIN" ]; then
    run_test "D1.2-11c: smoke.sh passa com binário real com candle" \
        "$SMOKE" "$REAL_BIN" "0.1.0"
else
    echo "--- D1.2-11c: smoke.sh com binário real (PULADO - binário não existe em $REAL_BIN)"
fi

rm -f "$TMP_BIN" "$TMP_BIN_DEFAULT"

# D1.2-12: actionlint pinning em workflows

# Teste com workflow com pinning incorreto
TMP_WF=$(mktemp)
cat > "$TMP_WF" <<'EOF'
name: Test
on: push
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
EOF
run_test "D1.2-12: deteta pinning incorreto (teste customizado)" \
    bash -c "! check_pinning \"$TMP_WF\""

# Testa workflows reais do repo (incluindo release.yml)
run_test "D1.2-12: actionlint passa nos workflows do repo" \
    bash -c "actionlint \"$REPO_ROOT/.github/workflows/ci.yml\" \"$REPO_ROOT/.github/workflows/osv-scanner.yml\" \"$REPO_ROOT/.github/workflows/release.yml\" 2>&1"

run_test "D1.2-12: pinning correto nos workflows do repo" \
    bash -c "check_pinning \"$REPO_ROOT/.github/workflows/ci.yml\" && check_pinning \"$REPO_ROOT/.github/workflows/osv-scanner.yml\" && check_pinning \"$REPO_ROOT/.github/workflows/release.yml\""

rm -f "$TMP_WF"

echo
echo "=== Resultado: $PASS passaram, $FAIL falharam ==="
[ $FAIL -eq 0 ]