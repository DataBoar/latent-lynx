#!/usr/bin/env bash
# test-aceitacao-doc.sh — frases contra o A2.3-4 de scripts/sbom/aceitacao.sh (M2.7, issue #66).
# Roda o aceitacao.sh real numa árvore temporária que só tem o docs/ops/SBOM.md de
# cada caso, sob LC_ALL=C e C.UTF-8. Uso: scripts/sbom/test-aceitacao-doc.sh

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
T="$(mktemp -d)" || exit 1
trap 'rm -rf "$T"' EXIT
mkdir -p "$T/scripts/sbom" "$T/docs/ops" || exit 1
cp "$SCRIPT_DIR/aceitacao.sh" "$T/scripts/sbom/" || exit 1

PASS=0
FAIL=0

# caso <PASSOU|FALHOU> <palavra do contêiner> <linha a mais>
caso() {
    local esperado="$1" palavra="$2" linha="$3" loc saida
    printf '%s\n' "Adaptação sem $palavra: sem imagem e sem syft." \
        'Os pesos ficam fora; confira os hashes com sha256sum.' \
        'sbom-runtime.cdx.json e sbom-application.cdx.json' \
        "$linha" >"$T/docs/ops/SBOM.md"
    for loc in C C.UTF-8; do
        # env -i: sem funções nem aliases de grep herdados de quem chama.
        saida="$(env -i PATH="$PATH" LC_ALL="$loc" bash "$T/scripts/sbom/aceitacao.sh" M2.3 2>&1)"
        if grep -q "^$esperado A2\.3-4\$" <<<"$saida"; then
            PASS=$((PASS + 1))
        else
            echo "FALHOU $loc: esperado $esperado para '$palavra' / '$linha'"
            FAIL=$((FAIL + 1))
        fi
    done
}

# F1: o termo do contêiner, com e sem acento, em qualquer caixa.
caso PASSOU 'contêiner' ''
caso PASSOU 'conteiner' ''
caso PASSOU 'CONTÊINER' ''
caso FALHOU 'docker' ''

# F2: 'atest' dentro de outra palavra não é atestado.
caso PASSOU 'contêiner' 'O runner é ubuntu-latest.'
caso PASSOU 'contêiner' 'This is the greatest risk.'

# Atestado afirmado falha; negado ou futuro passa.
caso FALHOU 'contêiner' 'O build é atestado.'
caso FALHOU 'contêiner' 'Atestado de procedência incluído.'
caso FALHOU 'contêiner' 'Release with attestation.'
caso FALHOU 'contêiner' 'uses: actions/attest-build-provenance'
caso FALHOU 'contêiner' 'job build_attestation'
caso FALHOU 'contêiner' 'O campo provenanceAttestation vai na Release.'
caso PASSOU 'contêiner' 'O build não é atestado.'
caso PASSOU 'contêiner' 'O BUILD NÃO É ATESTADO.'
caso PASSOU 'contêiner' 'Sai sem attestation.'
caso PASSOU 'contêiner' 'O atestado fica para a M2.4.'

# A negação vale para a oração dela, não para a linha inteira.
caso FALHOU 'contêiner' 'O build é atestado, sem custo extra.'
caso FALHOU 'contêiner' 'O build é atestado (sem custo extra).'
caso FALHOU 'contêiner' 'O build é atestado sem custo extra.'
caso FALHOU 'contêiner' 'O build não muda. O binário é atestado.'
caso FALHOU 'contêiner' 'O build não muda; o binário é atestado.'
caso FALHOU 'contêiner' 'O build é atestado — sem custo extra.'
caso PASSOU 'contêiner' 'O SBOM sai na Release, sem atestado.'
caso PASSOU 'contêiner' 'O binário tem SBOM. O atestado fica para a M2.4, com a procedência.'

echo "test-aceitacao-doc: $PASS passaram, $FAIL falharam"
[ "$FAIL" -eq 0 ]
