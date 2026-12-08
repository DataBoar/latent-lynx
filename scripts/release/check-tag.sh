#!/usr/bin/env bash
# check-tag.sh — valida tag de release (D1.2-3 a D1.2-7)
# Entrada: <tag> <cargo_version> <changelog_path>
# Saída: X.Y.Z no stdout e exit 0, ou exit 1 com "release: fatal: <motivo>" no stderr

set -uo pipefail

TAG="${1:-}"
CARGO_VERSION="${2:-}"
CHANGELOG_PATH="${3:-}"

if [ -z "$TAG" ] || [ -z "$CARGO_VERSION" ] || [ -z "$CHANGELOG_PATH" ]; then
    echo "release: fatal: bad_tag_format" >&2
    exit 1
fi

# D1.2-3, D1.2-5: formato da tag
# vX.Y.Z ou vX.Y.Z-rc.N (sem zeros à esquerda, exceto 0)
if [[ ! "$TAG" =~ ^v([0-9]+)\.([0-9]+)\.([0-9]+)(-rc\.([0-9]+))?$ ]]; then
    echo "release: fatal: bad_tag_format" >&2
    exit 1
fi

# Não permite zeros à esquerda (exceto o próprio 0)
MAJOR="${BASH_REMATCH[1]}"
MINOR="${BASH_REMATCH[2]}"
PATCH="${BASH_REMATCH[3]}"
RC="${BASH_REMATCH[5]:-}"

for part in "$MAJOR" "$MINOR" "$PATCH"; do
    if [[ ${#part} -gt 1 && "$part" =~ ^0 ]]; then
        echo "release: fatal: bad_tag_format" >&2
        exit 1
    fi
done

if [ -n "$RC" ] && [[ ${#RC} -gt 1 && "$RC" =~ ^0 ]]; then
    echo "release: fatal: bad_tag_format" >&2
    exit 1
fi

TAG_VERSION="${MAJOR}.${MINOR}.${PATCH}"

# D1.2-6: versão da tag == Cargo.toml
if [ "$TAG_VERSION" != "$CARGO_VERSION" ]; then
    echo "release: fatal: version_mismatch: tag=$TAG_VERSION cargo=$CARGO_VERSION" >&2
    exit 1
fi

# D1.2-7: CHANGELOG tem seção para tag final (não rc)
if [ -z "$RC" ]; then
    if ! grep -q "^## \[$TAG_VERSION\] - " "$CHANGELOG_PATH"; then
        echo "release: fatal: changelog_missing_section: $TAG_VERSION" >&2
        exit 1
    fi
    # Verifica se não é "Unreleased"
    if grep -q "^## \[$TAG_VERSION\] - Unreleased$" "$CHANGELOG_PATH" || grep -q "^## \[$TAG_VERSION\] - Unreleased[[:space:]]*$" "$CHANGELOG_PATH"; then
        echo "release: fatal: changelog_undated: $TAG_VERSION" >&2
        exit 1
    fi
fi

# Sucesso
echo "$TAG_VERSION"
exit 0