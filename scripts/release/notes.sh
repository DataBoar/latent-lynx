#!/usr/bin/env bash
# notes.sh — gera notas da release (D1.2-8)
# Entrada: <tag> <changelog_path>
# Saída: notas no stdout, exit 1 se seção não existe na tag final

set -uo pipefail

TAG="${1:-}"
CHANGELOG_PATH="${2:-}"

if [ -z "$TAG" ] || [ -z "$CHANGELOG_PATH" ]; then
    exit 1
fi

# Extrai versão base da tag
if [[ ! "$TAG" =~ ^v([0-9]+)\.([0-9]+)\.([0-9]+)(-rc\.([0-9]+))?$ ]]; then
    exit 1
fi

VERSION="${BASH_REMATCH[1]}.${BASH_REMATCH[2]}.${BASH_REMATCH[3]}"
RC="${BASH_REMATCH[5]:-}"

if [ -n "$RC" ]; then
    # Pré-versão: texto fixo
    echo "Pré-versão de teste do release CI. Não usar em produção."
    exit 0
fi

# Tag final: corpo da seção do CHANGELOG até o próximo "## ["
# Usa awk para extrair a seção
awk -v ver="${VERSION//./\\.}" '
    /^## \[/ {
        if (in_section) exit
        if ($0 ~ "^## \\[" ver "\\] - ") in_section = 1
        next
    }
    in_section { print }
' "$CHANGELOG_PATH"

# Se não encontrou a seção, exit 1
if [ "${PIPESTATUS[0]}" -ne 0 ] || [ -z "$(awk -v ver="${VERSION//./\\.}" '/^## \[/ { if (in_section) exit; if ($0 ~ "^## \\[" ver "\\] - ") in_section = 1; next } in_section { print }' "$CHANGELOG_PATH")" ]; then
    exit 1
fi

exit 0