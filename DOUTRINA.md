# DOUTRINA — Latent Lynx

Princípios invioláveis. Se algo aqui for violado, PARE.

## 1. Filosofia Unix — uma coisa muito bem
O Lynx faz **vetorização local e nada mais**. NÃO faz inventário/parsing (Quati), NÃO faz scan de PII (Boar), NÃO gera texto (não é brain). Domínio único e inviolável.

## 2. Air-gapped / zero-python
Binário **Rust** único. **Proibido** arrastar o stack de ML do Python (`pip`, `torch`, `transformers`) ou C++ pesado. → **`candle`** (puro-Rust). **NÃO `rust-bert`** (arrasta `libtorch` = exatamente o bloat que recusamos). `ort` (ONNX) só se inevitável (adiciona dep C).

## 3. Sem LLM, sem geração
Embeddings são **ML para busca**, não geração. Consistente com a doutrina do ecossistema ("IA determinística, sem LLM/generativa"). O Lynx **recupera**, nunca **inventa**.

## 4. Distinto do ML do Boar (missão e output diferentes)
- ML do **Boar** = **classificar** PII/sensível (RF/TF-IDF/DL/Clojure → **findings**/evidência).
- ML do **Lynx** = **recuperar** por similaridade (embeddings → **vetores**/busca).
Missão diferente, output diferente. **Nunca confundir nem fundir.** O Lynx não classifica PII; o Boar não faz busca semântica.

## 5. Soberania — não exfiltrar
Local-first, sem call-home. O propósito **é** parar de mandar o repositório pra LLMs externas. O conteúdo fica na máquina; o que sai (se sair) é decisão **explícita** do operador.

## 6. I/O determinístico + fail-graceful
Consome JSONL no **contrato mínimo agnóstico** `{ excerpt, id|path }` (hash de origem opcional). **Quati é um adapter** (`type=file` + `excerptStatus=EXCERPT_OK`), não o núcleo. **Nunca** panica em arquivo malformado — erro estruturado, segue o pipeline. Cada registro tem teto de tamanho (CWE-400). Mesmo input → mesmo output (reprodutível).

## 7. Store local, sem servidor
`sqlite-vec` embarcado (alinha com o SQLite do Boar). **Proibido** banco vetorial em servidor (Milvus/Qdrant-server) — viola local-only/air-gapped.

## 8. HITL
O operador manda. O Lynx é ferramenta, não agente. Zero autonomia de decisão.
