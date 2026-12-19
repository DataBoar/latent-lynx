#!/usr/bin/env python3
"""validate.py — valida um SBOM CycloneDX 1.5 contra os schemas locais.

Uso: python3 scripts/sbom/validate.py <arquivo.cdx.json>

Sem rede: os $ref são resolvidos só pelos três schemas copiados em
scripts/sbom/schema/ (bom-1.5, spdx, jsf), montando um
referencing.Registry pelos $id dos arquivos e usando o Draft7Validator.

Exit: 0 válido; 1 inválido (imprime o caminho do erro); 2 sem o módulo
jsonschema (mensagem "jsonschema ausente" — nunca sucesso).
"""

import json
import sys
from pathlib import Path

SCHEMA_DIR = Path(__file__).resolve().parent / "schema"
SCHEMAS = ("bom-1.5.schema.json", "spdx.schema.json", "jsf-0.82.schema.json")


def main() -> int:
    try:
        import jsonschema
        import referencing
    except ImportError:
        print("jsonschema ausente", file=sys.stderr)
        return 2

    if len(sys.argv) != 2:
        print(f"uso: {sys.argv[0]} <arquivo.cdx.json>", file=sys.stderr)
        return 2

    alvo = Path(sys.argv[1])
    try:
        documento = json.loads(alvo.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        print(f"arquivo ilegível ou não-JSON: {exc}", file=sys.stderr)
        return 1

    bom = json.loads((SCHEMA_DIR / SCHEMAS[0]).read_text(encoding="utf-8"))

    import referencing.jsonschema as rjs

    registry = referencing.Registry()
    for nome in SCHEMAS:
        conteudo = json.loads((SCHEMA_DIR / nome).read_text(encoding="utf-8"))
        recurso = referencing.Resource.from_contents(
            conteudo, default_specification=rjs.DRAFT7
        )
        registry = registry.with_resource(uri=conteudo["$id"], resource=recurso)

    validador = jsonschema.Draft7Validator(bom, registry=registry)

    erros = sorted(validador.iter_errors(documento), key=lambda e: list(e.absolute_path))
    if erros:
        for erro in erros[:5]:
            caminho = "/".join(str(p) for p in erro.absolute_path) or "(raiz)"
            print(f"inválido: {caminho}: {erro.message}", file=sys.stderr)
        return 1

    return 0


if __name__ == "__main__":
    sys.exit(main())
