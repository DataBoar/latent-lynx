# MiniLM parity fixture (`latent-lynx#24`)

`parity_ref.json` holds sentence-transformers reference vectors for the canary string in the same directory tree.

Regenerate offline (weights at operator path):

```bash
python3 scripts/gen_minilm_parity_ref.py
```

Tolerance (`max_abs_diff`, `min_cosine`) comes from **measured** Rust vs ST — do not loosen without re-measuring and thread approval on #24.

## Per-text parity of the registry models (M5.1, D5.1-5, `latent-lynx#56`)

`parity_ref_<id>.json` (one per id of `KNOWN_MODELS` in `src/embed.rs`) holds one
sentence-transformers vector per text: 20 synthetic pt-BR texts plus 2 English canaries
(`PARITY_TEXTS` in the script; no private notes). Each case stores the **raw** text and the
role. Role `any` (L6, L12: no prefix) is checked through `embed` and `embed_query`; e5 has a
`query` case (`embed_query`, which adds `query: `) and a `passage` case (`embed`, which adds
`passage: `) per text. Criterion: cosine >= 0.999 **per text** (`tolerance.min_cosine_similarity_per_text`).

The reference model is assembled explicitly (Transformer + mean Pooling + Normalize) with the
bundle's own `tokenizer.json`, because the bundles carry no `modules.json` and no
`tokenizer_config.json` (AutoTokenizer would pick a WordPiece `BertTokenizer` for the L12).
Each text is encoded alone (no batch padding), and the script aborts if the reference token
ids differ from `tokenizers.Tokenizer.from_file(<bundle>/tokenizer.json)` under the attention mask.

Command that generated the committed fixtures (2026-12-08; sentence-transformers 6.3.0,
transformers 5.27.0, torch 2.15.0+cu132 from PyPI running on CPU, CUDA unavailable):

```bash
export HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1 CUDA_VISIBLE_DEVICES=""
M=~/.cache/latent-lynx/models
st() { uv run -q --no-project --python 3.13 --with sentence-transformers python scripts/gen_minilm_parity_ref.py "$@"; }
st --model-dir models/all-MiniLM-L6-v2 --model-id candle-minilm-l6-v2 --max-seq-length 128
st --model-dir $M/paraphrase-multilingual-MiniLM-L12-v2 --model-id candle-paraphrase-multilingual-minilm-l12-v2 --max-seq-length 128
st --model-dir $M/multilingual-e5-small --model-id candle-multilingual-e5-small \
   --query-prefix "query: " --passage-prefix "passage: " --max-seq-length 512
```

Check (every bundle in the environment needs its fixture; a missing one fails):

```bash
LYNX_MODEL_DIR=$PWD/models/all-MiniLM-L6-v2 \
LYNX_RETRIEVAL_MODEL_DIRS=$M/paraphrase-multilingual-MiniLM-L12-v2:$M/multilingual-e5-small \
cargo test --features candle --test minilm_parity -- --nocapture
```
