#!/usr/bin/env bash
# smoke.sh — verificação rápida do binário (D1.2-11)
# Entrada: <binario_path> <versao_esperada>
# Saída: exit 0 se 3 verificações passam; exit 1 com motivo no stderr

set -uo pipefail

BIN="${1:-}"
EXPECTED_VERSION="${2:-}"

if [ -z "$BIN" ] || [ -z "$EXPECTED_VERSION" ]; then
    echo "smoke: fatal: argumentos insuficientes" >&2
    exit 1
fi

if [ ! -f "$BIN" ] || [ ! -x "$BIN" ]; then
    echo "smoke: fatal: binário não existe ou não é executável" >&2
    exit 1
fi

# 1. --version imprime exatamente latent-lynx X.Y.Z
VERSION_OUT=$("$BIN" --version 2>/dev/null)
VERSION_EXIT=$?
if [ $VERSION_EXIT -ne 0 ]; then
    echo "smoke: fatal: --version exit $VERSION_EXIT" >&2
    exit 1
fi
EXPECTED="latent-lynx ${EXPECTED_VERSION}"
if [ "$VERSION_OUT" != "$EXPECTED" ]; then
    echo "smoke: fatal: version mismatch: got '$VERSION_OUT', expected '$EXPECTED'" >&2
    exit 1
fi

# Diretório temporário para testes de modelo-dir vazio
TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT

# 2. --embedder candle sem --model-dir falha com "requires --model-dir"
OUT=$("$BIN" --embedder candle --db "$TMPDIR/test.db" 2>&1)
EXIT=$?
if [ $EXIT -eq 0 ]; then
    echo "smoke: fatal: --embedder candle sem --model-dir deveria falhar" >&2
    exit 1
fi
if ! echo "$OUT" | grep -q "requires --model-dir"; then
    echo "smoke: fatal: stderr não contém 'requires --model-dir': $OUT" >&2
    exit 1
fi

# 3. --embedder candle --model-dir <vazio> falha sem criar arquivo no dir
OUT=$("$BIN" --embedder candle --model-dir "$TMPDIR" --db "$TMPDIR/test.db" 2>&1)
EXIT=$?
if [ $EXIT -eq 0 ]; then
    echo "smoke: fatal: --embedder candle --model-dir vazio deveria falhar" >&2
    exit 1
fi
# Verifica que nenhum arquivo foi criado no dir de pesos
if [ -n "$(ls -A "$TMPDIR" 2>/dev/null)" ]; then
    echo "smoke: fatal: arquivos criados no model-dir vazio: $(ls -A "$TMPDIR")" >&2
    exit 1
fi

# 4. Com M1.4 no main: sem --embedder (padrão candle) falha com "requires --model-dir"
OUT=$("$BIN" --db "$TMPDIR/test2.db" 2>&1)
EXIT=$?
if [ $EXIT -eq 0 ]; then
    echo "smoke: fatal: sem --embedder (padrão candle) deveria falhar" >&2
    exit 1
fi
if ! echo "$OUT" | grep -q "requires --model-dir"; then
    echo "smoke: fatal: stderr sem 'requires --model-dir': $OUT" >&2
    exit 1
fi

exit 0