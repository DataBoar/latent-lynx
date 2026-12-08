#!/usr/bin/env bash
# package.sh — empacota binário e gera SHA256SUMS (D1.2-9, D1.2-10)
# Entrada: <tag> <target> <binario_path> <dir_saida>
# Saída: <dir_saida>/latent-lynx-<V>-<T>.tar.gz e <dir_saida>/SHA256SUMS

set -uo pipefail

TAG="${1:-}"
TARGET="${2:-}"
BIN_PATH="${3:-}"
OUT_DIR="${4:-}"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

if [ -z "$TAG" ] || [ -z "$TARGET" ] || [ -z "$BIN_PATH" ] || [ -z "$OUT_DIR" ]; then
    echo "package: fatal: argumentos insuficientes" >&2
    exit 1
fi

# Verifica se binário existe
if [ ! -f "$BIN_PATH" ] || [ ! -x "$BIN_PATH" ]; then
    echo "package: fatal: binário não existe ou não é executável: $BIN_PATH" >&2
    exit 1
fi

# Verifica se dir_saida já existe
if [ -e "$OUT_DIR" ]; then
    echo "package: fatal: diretório de saída já existe: $OUT_DIR" >&2
    exit 1
fi

# Cria dir_saida
mkdir -p "$OUT_DIR"

# Extrai versão base da tag
if [[ ! "$TAG" =~ ^v([0-9]+)\.([0-9]+)\.([0-9]+)(-rc\.([0-9]+))?$ ]]; then
    echo "package: fatal: bad_tag_format" >&2
    exit 1
fi

VERSION="${BASH_REMATCH[1]}.${BASH_REMATCH[2]}.${BASH_REMATCH[3]}"
RC="${BASH_REMATCH[5]:-}"

if [ -n "$RC" ]; then
    V="${VERSION}-rc.${RC}"
else
    V="${VERSION}"
fi

PACKAGE_DIR="latent-lynx-${V}-${TARGET}"
TAR_NAME="${PACKAGE_DIR}.tar.gz"

mkdir -p "$OUT_DIR/$PACKAGE_DIR"

# Copia binário com modo 0755
cp "$BIN_PATH" "$OUT_DIR/$PACKAGE_DIR/latent-lynx"
chmod 0755 "$OUT_DIR/$PACKAGE_DIR/latent-lynx"

# Copia arquivos do pacote (do repo root)
cp "$REPO_ROOT/LICENSE" "$OUT_DIR/$PACKAGE_DIR/"
cp "$REPO_ROOT/README.md" "$OUT_DIR/$PACKAGE_DIR/"
cp "$REPO_ROOT/CHANGELOG.md" "$OUT_DIR/$PACKAGE_DIR/"
cp "$REPO_ROOT/models/README.md" "$OUT_DIR/$PACKAGE_DIR/"

# Cria tar.gz
tar -czf "$OUT_DIR/$TAR_NAME" -C "$OUT_DIR" "$PACKAGE_DIR"

# Gera SHA256SUMS
cd "$OUT_DIR" || exit 1
sha256sum "$TAR_NAME" > SHA256SUMS

# Verifica checksum
sha256sum -c SHA256SUMS >/dev/null 2>&1 || exit 1

exit 0