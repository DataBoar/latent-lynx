---
name: project-estado-lynx
description: Estado do latent-lynx em 2027-01-02: M6 na main, suíte v2 medida na PR 90, nenhum modelo recomendado para pt-BR, e a fila a seguir
metadata:
  type: project
---
Estado em 2027-01-02. Conferir no GitHub antes de agir: este arquivo envelhece.

**Na `main`:** v0.1.0 publicada (2026-12-08); M6 com contrato de contexto 2.0.0, namespace, filtros e orçamento em bytes (#87); desenho da M5.3 (#89).

**Aberta: PR #90** (branch `tarefa/M5.3-suite-v2`). Suíte de retrieval v2. Só o operador mescla: `merge-green DataBoar/latent-lynx#90`. Fecha a #88 e a #60.

**Resultado da M5.3:** nenhum candidato passou na regra. O README não recomenda modelo para pt-BR; o padrão segue o L6.

| mrr@10 | pt-pt | en-pt | en-en |
|---|---:|---:|---:|
| L6 | 0,036 | 0,092 | 0,628 |
| L12 | 0,290 | 0,410 | 0,238 |
| e5 | 0,254 | 0,132 | 0,433 |

**Fila depois da #90:**
1. #76 (lexical e híbrido): desenho próprio, medido na suíte v2. Pergunta: melhora o português sem perder o inglês?
2. #77 (incrementalidade) e #82 ("já vimos isso?"): pedem desenho próprio.
3. #74 (orçamento em tokens): espera a TSP#61 escolher harness e modelo.
4. #39: só se prova com uma tag.

**Com o operador:**
- ADRs 0004, 0005, 0007 e 0008, ainda `Proposed`;
- premissa do selo da M3.3 (#43);
- #78 ou #81 como épica da M7;
- fechar a #40, que parece atendida;
- o gate deve acusar modelo do registro sem pesos? Hoje diz "tudo verificado" sem o L12.

**Fora deste repo:** KP#545 (kp-striker) e carrion-crow#128 não leem a v0.1.0. Só issue; nenhum arquivo deles foi alterado.

**Não verificado:** consumidor real lendo o `2.0.0`; desempenho com corpus grande; tempo de indexação da v2 (a máquina estava ocupada).

**Solto no clone, não é do PM:** `revisor-cego/feedback_sbom.md` e os pareceres `pr67`, `pr69` e `pr70`. Os pesos do e5 e do L12 em `models/` não entram no git.

**Why:** retomar sem reler o histórico. **How to apply:** ler isto, [[feedback_rituais_pm]] e a issue inteira antes de despachar.
