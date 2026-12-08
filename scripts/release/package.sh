#!/usr/bin/env bash
# package.sh — empacota binário e gera SHA256SUMS (D1.2-9, D1.2-10)
# Entrada: <tag> <target> <binario_path> <dir_saida>
# Saída: <dir_saida>/latent-lynx-<V>-<T>.tar.gz e <dir_saida>/SHA256SUMS
# O staging do pacote é feito num diretório temporário à parte (com trap).

set -euo pipefail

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

# Verifica se dir_saida já existe (falha se existir; workflow deve passar caminho que não existe)
if [ -e "$OUT_DIR" ]; then
    echo "package: fatal: diretório de saída já existe: $OUT_DIR" >&2
    exit 1
fi

# Valida a tag antes de criar qualquer coisa
if [[ ! "$TAG" =~ ^v([0-9]+)\.([0-9]+)\.([0-9]+)(-rc\.([0-9]+))?$ ]]; then
    echo "package: fatal: bad_tag_format" >&2
    exit 1
fi

VERSION="${BASH_REMATCH[1]}.${BASH_REMATCH[2]}.${BASH_REMATCH[3]}"
RC="${BASH_REMATCH[5]:-}"

# Cria o diretório de saída só depois de validar a tag
mkdir -p "$OUT_DIR"

if [ -n "$RC" ]; then
    V="${VERSION}-rc.${RC}"
else
    V="${VERSION}"
fi

PACKAGE_DIR="latent-lynx-${V}-${TARGET}"
TAR_NAME="${PACKAGE_DIR}.tar.gz"

# Staging num diretório temporário à parte (com trap)
STAGING_ROOT=$(mktemp -d)
trap 'rm -rf "$STAGING_ROOT"' EXIT

mkdir -p "$STAGING_ROOT/$PACKAGE_DIR"

# Copia binário com modo 0755
cp "$BIN_PATH" "$STAGING_ROOT/$PACKAGE_DIR/latent-lynx"
chmod 0755 "$STAGING_ROOT/$PACKAGE_DIR/latent-lynx"

# Copia arquivos do pacote (do repo root)
cp "$REPO_ROOT/LICENSE" "$STAGING_ROOT/$PACKAGE_DIR/"
cp "$REPO_ROOT/README.md" "$STAGING_ROOT/$PACKAGE_DIR/"
cp "$REPO_ROOT/CHANGELOG.md" "$STAGING_ROOT/$PACKAGE_DIR/"
mkdir -p "$STAGING_ROOT/$PACKAGE_DIR/models"
cp "$REPO_ROOT/models/README.md" "$STAGING_ROOT/$PACKAGE_DIR/models/"

# Cria tar.gz no OUT_DIR
tar -czf "$OUT_DIR/$TAR_NAME" -C "$STAGING_ROOT" "$PACKAGE_DIR"

# Gera SHA256SUMS no OUT_DIR (com nome do arquivo sem caminho)
(cd "$OUT_DIR" && sha256sum "$TAR_NAME" > SHA256SUMS)

# Verifica checksum (deve rodar de dentro do OUT_DIR pois SHA256SUMS tem nomes sem caminho)
(cd "$OUT_DIR" && sha256sum -c SHA256SUMS) >/dev/null 2>&1 || exit 1

exit 0