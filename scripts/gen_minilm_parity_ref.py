#!/usr/bin/env python3
"""Generate tests/fixtures/minilm_parity/parity_ref.json from sentence-transformers (offline).

Run once when refreshing the canary reference (latent-lynx#24). Requires local
weights at MODEL_DIR (no HuggingFace download).
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

CANARY = "lynx minilm parity canary 2026-09-30 latent-lynx#24"
MODEL_DIR = Path("/home/leitao/Projects/dev/latent-lynx/models/all-MiniLM-L6-v2")
OUT = Path(__file__).resolve().parents[1] / "tests/fixtures/minilm_parity/parity_ref.json"


def main() -> int:
    try:
        import numpy as np
        import sentence_transformers
        from sentence_transformers import SentenceTransformer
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
        "embedding": [float(x) for x in vec.tolist()],
        "tolerance": {
            "min_cosine_similarity": 0.999,
            "max_abs_diff_note": "filled after first Rust vs ST comparison",
            "max_abs_diff": None,
        },
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(ref, indent=2) + "\n", encoding="utf-8")
    print(f"wrote {OUT} (dim={ref['embedding_dim']}, st={ref['sentence_transformers_version']})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
