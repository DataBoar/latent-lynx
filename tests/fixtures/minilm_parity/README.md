# MiniLM parity fixture (`latent-lynx#24`)

`parity_ref.json` holds sentence-transformers reference vectors for the canary string in the same directory tree.

Regenerate offline (weights at operator path):

```bash
python3 scripts/gen_minilm_parity_ref.py
```

Tolerance (`max_abs_diff`, `min_cosine`) comes from **measured** Rust vs ST — do not loosen without re-measuring and thread approval on #24.
