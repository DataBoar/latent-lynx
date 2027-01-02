# Plano: recuperação contextual sob orçamento (M6)

Status: aceito em 2027-01-01; fases 2 e 3 implementadas, menos a contagem em tokens. Refs #72, #73. Contrato em [`desenho/M6.1.md`](desenho/M6.1.md), decisões no [ADR-0013](adr/ADR-0013-scoped-context-contract.md).

## Motivação

Quem monta contexto para um modelo precisa de três coisas que o `1.0.0` não dá: um teto de tamanho respeitado, a garantia de que os trechos são do projeto certo e a procedência de cada trecho. O Lynx entrega isso e continua só recuperando.

## Escopo

- Contrato `2.0.0`, pedido por flag, com namespace, filtros, orçamento e procedência.
- Seleção determinística sob limite rígido.
- Migração só aditiva do esquema do índice.

## Não objetivos

- Gerar texto, chamar LLM, abrir rede, baixar tokenizer ou pesos.
- Servidor HTTP ou MCP.
- Mudar o `1.0.0` ou aposentá-lo.
- Anunciar economia de tokens sem medição.
- Truncar ou resumir trechos.

## Fases

| Fase | Issue | Entrega | Só começa quando |
|---|---|---|---|
| 1 | #73 | este plano, desenho, ADR-0013, exemplos | (esta PR) |
| 2 | #75 | `--namespace`, filtros, esquema 2, envelope `2.0.0` sem orçamento | ADR-0013 aceito |
| 3 | #74 | `--budget` em bytes e em tokens, seleção, registro de perfis | fase 2 na `main` |
| 4 | #76, #77, #82 | avaliação de lexical, incrementalidade e consulta por item | desenho próprio de cada uma; a #76 também espera a Pe |

A #75 vem antes da #74 porque o envelope e a ordem total nascem nela. A issue #72 lista as duas na ordem inversa, mas ambas só dependem da #73.

## Riscos

| Risco | Como tratamos |
|---|---|
| Contagem "exata" do tokenizer errado | perfil por id e sha256; o perfil volta no envelope; sem perfil, não há tokens |
| Modelo-alvo sem tokenizer público | o contrato não inventa: orçamento em `utf8-bytes`, ou um perfil marcado `estimate` |
| Índice antigo sem namespace | recusado no `2.0.0`, com mensagem; reindexar num `--db` novo |
| Varredura exata lenta em índice grande | medida com 1 mil, 20 mil e 100 mil registros `mock` (desenho M6.1); falta com vetores reais, antes de publicar limite |
| Consumidor lê o `2.0.0` como `1.0.0` | `kind` e versão diferentes; o KP já confere os dois |

## Validação

1. O teste `tests/contrato_contexto.rs` compara a saída real do binário com a fixture do `1.0.0` e confere os exemplos do `2.0.0`.
2. Nas fases 2 e 3, o mesmo validador roda sobre a saída real do `2.0.0`.
3. Com filtro, o resultado é igual ao da busca exata no mesmo subconjunto.
4. Propriedade: a soma dos custos selecionados nunca passa do limite.
5. Revisão de arquitetura e segurança do desenho antes da fase 2.

## Decisões do operador

1. ADR-0013, com um namespace por índice: **aceito** em 2027-01-01.
2. Na #74, nenhum tokenizer-alvo por ora: o orçamento fica em `utf8-bytes` (2027-01-02). Retomar quando a TSP#61 escolher o primeiro harness e o modelo, se o tokenizer dele for público e tiver licença compatível.
