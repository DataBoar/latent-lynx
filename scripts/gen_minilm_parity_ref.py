#!/usr/bin/env python3
"""Generate sentence-transformers parity references (offline).

Two modes:

* No arguments: regenerates ``tests/fixtures/minilm_parity/parity_ref.json``, the single
  English canary for all-MiniLM-L6-v2 (latent-lynx#24). Unchanged behavior.
* ``--model-dir DIR --model-id ID [--query-prefix P] [--passage-prefix P] [--max-seq-length N]``:
  writes ``tests/fixtures/minilm_parity/parity_ref_<ID>.json`` (or ``--out``) with one
  reference vector per text of ``PARITY_TEXTS`` (M5.1, D5.1-5, latent-lynx#56). The fixture
  stores the raw text and the role; the Rust test calls ``embed`` (passage) or
  ``embed_query`` (query), which apply the prefix of the model registry.

The reference model is assembled explicitly (Transformer + mean Pooling + L2 Normalize),
because the local bundles only carry ``config.json``, ``model.safetensors`` and
``tokenizer.json`` (no ``modules.json``). Texts are encoded one at a time (no batch, no
padding), as the lynx does. The token ids of the reference tokenizer are compared with
``tokenizers.Tokenizer.from_file(<bundle>/tokenizer.json)``; any divergence aborts, since the
reference would then be built on a wrong tokenization.

Requires local weights (no HuggingFace download). Command used for the M5.1 fixtures is in
``tests/fixtures/minilm_parity/README.md``.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

CANARY = "lynx minilm parity canary 2026-09-30 latent-lynx#24"
MODEL_DIR = Path("/home/leitao/Projects/dev/latent-lynx/models/all-MiniLM-L6-v2")
FIXTURE_DIR = Path(__file__).resolve().parents[1] / "tests/fixtures/minilm_parity"
OUT = FIXTURE_DIR / "parity_ref.json"

# Synthetic texts written for the parity check (no private notes). 20 pt-BR + 2 en canaries.
# All well below 128 tokens, so the truncation of the lynx (128 / 512) never applies.
PARITY_TEXTS: list[tuple[str, str, str]] = [
    ("pt01", "pt-BR", "lynx canário de paridade em português, M5.1, latent-lynx#56"),
    ("pt02", "pt-BR", "O disco do notebook encheu porque o /tmp é montado em memória."),
    (
        "pt03",
        "pt-BR",
        "Nunca abra um pull request em rascunho: ele gasta minutos de CI igual.",
    ),
    ("pt04", "pt-BR", "Licença com assinatura pós-quântica e verificação offline."),
    (
        "pt05",
        "pt-BR",
        "Qual ferramenta usar para delegar a tarefa ao desenvolvedor externo?",
    ),
    ("pt06", "pt-BR", "A reunião de quinta-feira foi remarcada para às 14h30."),
    ("pt07", "pt-BR", "O índice vetorial guarda vetores de 384 dimensões em SQLite."),
    (
        "pt08",
        "pt-BR",
        "Coração, ação, informação, pão e mãe: acentos e til em sequência.",
    ),
    (
        "pt09",
        "pt-BR",
        "Backup diário às 3h; retenção de 30 dias; restauração testada mensalmente.",
    ),
    (
        "pt10",
        "pt-BR",
        "A LGPD exige base legal para o tratamento de dados pessoais sensíveis.",
    ),
    ("pt11", "pt-BR", "Erro: permissão negada ao gravar em /var/lib/lynx/index.db"),
    ("pt12", "pt-BR", "Receita de bolo de fubá com goiabada, sem glúten."),
    (
        "pt13",
        "pt-BR",
        "O cliente pediu um relatório em Excel com as colunas CPF, nome e e-mail.",
    ),
    (
        "pt14",
        "pt-BR",
        "Revisão cega primeiro, confronto depois: o revisor não lê os pareceres antes.",
    ),
    ("pt15", "pt-BR", "Por que o teste falhou só no CI e passou na máquina local?"),
    (
        "pt16",
        "pt-BR",
        "Trocar o modelo exige reindexar: vetores de modelos diferentes não se misturam.",
    ),
    (
        "pt17",
        "pt-BR",
        "A chuva forte alagou a rua e o ônibus atrasou quarenta minutos.",
    ),
    (
        "pt18",
        "pt-BR",
        "Versão 0.1.0 publicada com binário estático e checksums SHA-256.",
    ),
    ("pt19", "pt-BR", "Como configurar a VPN WireGuard no roteador de casa?"),
    (
        "pt20",
        "pt-BR",
        "Ação recomendada: atualizar a dependência vulnerável e rodar a suíte inteira.",
    ),
    ("en01", "en", CANARY),
    ("en02", "en", "disk full on the laptop because of tmp"),
]


def _sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def _f32(x: float) -> float:
    # 9 significant digits round-trip a float32 exactly and keep the fixture small.
    return float(f"{x:.9g}")


def legacy_canary() -> int:
    try:
        import numpy as np

        # sentence-transformers is optional: it only exists under
        # `uv run --with sentence-transformers` (fixtures README), never in the repo's
        # environment, so pyright cannot resolve it. The ignore is per line and names the rule.
        import sentence_transformers  # pyright: ignore[reportMissingImports]
        from sentence_transformers import SentenceTransformer  # pyright: ignore[reportMissingImports]
    except ImportError as e:
        print(f"missing dependency: {e}", file=sys.stderr)
        return 2

    if not MODEL_DIR.is_dir():
        print(f"model dir missing: {MODEL_DIR}", file=sys.stderr)
        return 1

    model = SentenceTransformer(str(MODEL_DIR), device="cpu", local_files_only=True)
    vec = model.encode(CANARY, normalize_embeddings=True, convert_to_numpy=True)
    vec = np.asarray(vec, dtype=np.float64)

    ref = {
        "canary_text": CANARY,
        "model_id": "sentence-transformers/all-MiniLM-L6-v2",
        "model_dir_note": "generated from operator bundle; weights not in git",
        "sentence_transformers_version": sentence_transformers.__version__,
        "embedding_dim": int(vec.shape[0]),
        "embedding": [float(x) for x in np.ravel(vec)],
        "tolerance": {
            "min_cosine_similarity": 0.999,
            "max_abs_diff_note": "filled after first Rust vs ST comparison",
            "max_abs_diff": None,
        },
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(ref, indent=2) + "\n", encoding="utf-8")
    print(
        f"wrote {OUT} (dim={ref['embedding_dim']}, st={ref['sentence_transformers_version']})"
    )
    return 0


def multi_text(args: argparse.Namespace) -> int:
    try:
        import numpy as np

        # sentence-transformers, torch and transformers are optional: they only exist under
        # `uv run --with sentence-transformers` (fixtures README), never in the repo's
        # environment, so pyright cannot resolve them. The ignore is per line and names the rule.
        import sentence_transformers  # pyright: ignore[reportMissingImports]
        import tokenizers
        import torch  # pyright: ignore[reportMissingImports]
        import transformers  # pyright: ignore[reportMissingImports]
        from sentence_transformers import SentenceTransformer, models  # pyright: ignore[reportMissingImports]
    except ImportError as e:
        print(f"missing dependency: {e}", file=sys.stderr)
        return 2

    model_dir = Path(args.model_dir)
    if not model_dir.is_dir():
        print(f"model dir missing: {model_dir}", file=sys.stderr)
        return 1
    out = (
        Path(args.out) if args.out else FIXTURE_DIR / f"parity_ref_{args.model_id}.json"
    )

    transformer = models.Transformer(
        str(model_dir),
        max_seq_length=args.max_seq_length,
        model_kwargs={"local_files_only": True},
        processor_kwargs={"local_files_only": True},
    )
    auto_tok_class = type(transformer.tokenizer).__name__
    # Without tokenizer_config.json, AutoTokenizer picks the class by `model_type: bert` and may
    # ignore tokenizer.json (the L12 got a WordPiece BertTokenizer for an XLM-R Unigram vocab).
    # The reference therefore uses exactly the bundle's tokenizer.json, as the lynx does.
    tok_obj = tokenizers.Tokenizer.from_file(str(model_dir / "tokenizer.json"))
    pad_cfg = tok_obj.padding
    pad_token = pad_cfg["pad_token"] if pad_cfg else None
    if pad_token is None:
        pad_token = next(
            t for t in ("<pad>", "[PAD]") if tok_obj.token_to_id(t) is not None
        )
    tok_obj.no_padding()
    tok_obj.no_truncation()
    transformer.processor = transformers.PreTrainedTokenizerFast(
        tokenizer_object=tok_obj, pad_token=pad_token
    )
    dim = transformer.get_embedding_dimension()
    pooling = models.Pooling(dim, pooling_mode="mean")
    model = SentenceTransformer(
        modules=[transformer, pooling, models.Normalize()], device="cpu"
    )
    model.eval()

    raw_tok = tokenizers.Tokenizer.from_file(str(model_dir / "tokenizer.json"))
    hf_tok = transformer.tokenizer
    print(
        f"model={args.model_id} tokenizer={type(hf_tok).__name__} (auto: {auto_tok_class}) "
        f"pad_token={pad_token} "
        f"max_seq_length={model.max_seq_length} pooling={pooling.get_config_dict()} "
        f"modules={[type(m).__name__ for m in model]}"
    )

    if args.query_prefix != args.passage_prefix:
        roles = [("query", args.query_prefix), ("passage", args.passage_prefix)]
    else:
        roles = [("any", args.passage_prefix)]

    cases = []
    for text_id, lang, text in PARITY_TEXTS:
        for role, prefix in roles:
            full = f"{prefix}{text}"
            hf_ids = hf_tok(full, add_special_tokens=True)["input_ids"]
            # The bundle's tokenizer.json may pad to a fixed length (L6: 128); compare only the
            # tokens under the attention mask, which are the ones the mean pooling sees.
            raw_enc = raw_tok.encode(full, add_special_tokens=True)
            raw_ids = [i for i, m in zip(raw_enc.ids, raw_enc.attention_mask) if m == 1]
            print(f"{text_id} {role} n_tokens={len(hf_ids)} ids={hf_ids}")
            if list(hf_ids) != list(raw_ids):
                print(
                    f"TOKENIZER MISMATCH {text_id} {role}: hf={hf_ids} raw={raw_ids}",
                    file=sys.stderr,
                )
                return 3
            if len(hf_ids) > args.max_seq_length:
                print(f"text {text_id} exceeds max_seq_length", file=sys.stderr)
                return 4
            with torch.no_grad():
                vec = model.encode(
                    full, normalize_embeddings=True, convert_to_numpy=True
                )
            vec = np.asarray(vec, dtype=np.float64)
            cases.append(
                {
                    "id": text_id,
                    "lang": lang,
                    "role": role,
                    "text": text,
                    "n_tokens": len(hf_ids),
                    "embedding": [_f32(x) for x in np.ravel(vec)],
                }
            )

    ref = {
        "model_id": args.model_id,
        "model_dir_note": "generated from local bundle; weights not in git",
        "safetensors_sha256": _sha256(model_dir / "model.safetensors"),
        "query_prefix": args.query_prefix,
        "passage_prefix": args.passage_prefix,
        "reference": {
            "modules": "Transformer + Pooling(mean) + Normalize, assembled explicitly",
            # Every text is checked to fit max_tokens_checked, so neither side truncates.
            "max_tokens_checked": args.max_seq_length,
            "st_max_seq_length": "no truncation (tokenizer.json without model_max_length)",
            "device": "cpu",
            "sentence_transformers_version": sentence_transformers.__version__,
            "transformers_version": transformers.__version__,
            "tokenizers_version": tokenizers.__version__,
            "torch_version": torch.__version__,
            "torch_cuda_available": bool(torch.cuda.is_available()),
        },
        "roles_note": (
            "role 'any': no prefix, the test checks embed and embed_query; "
            "'query'/'passage': the test calls embed_query/embed with the raw text"
        ),
        "embedding_dim": dim,
        "tolerance": {"min_cosine_similarity_per_text": 0.999},
        "cases": cases,
    }
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(
        json.dumps(ref, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(
        f"wrote {out} (cases={len(cases)}, dim={dim}, st={sentence_transformers.__version__})"
    )
    return 0


def main() -> int:
    if len(sys.argv) == 1:
        return legacy_canary()
    p = argparse.ArgumentParser(
        description="Generate sentence-transformers parity references (offline)."
    )
    p.add_argument("--model-dir", required=True)
    p.add_argument(
        "--model-id", required=True, help="registry id (src/embed.rs KNOWN_MODELS)"
    )
    p.add_argument("--out", default=None)
    p.add_argument("--query-prefix", default="")
    p.add_argument("--passage-prefix", default="")
    p.add_argument("--max-seq-length", type=int, default=128)
    return multi_text(p.parse_args())


if __name__ == "__main__":
    raise SystemExit(main())
