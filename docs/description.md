# Latent Lynx — descrição do projeto

## 2026-12-07 — Descrição inicial (pelo usuário, no chat)

O usuário pediu que o plano fosse montado a partir das issues abertas no GitHub e dos ADRs do repositório.

- **O produto:** camada de vetorização e busca semântica local e air-gapped do ecossistema Data Boar (ADR-0000), em Rust, com MiniLM via `candle` e o store `sqlite-vec` (ADR-0001). Só recupera: não gera texto, não é LLM nem agente.
- **#26:** corte da versão `v0.1.0`, com uma nota de escopo honesta.
- **#21:** dois SBOMs CycloneDX e a procedência do build (ADR-0003, proposto).
- **#25:** ingest do finding-set (JSONL) e emissão do handshake-digest do SDK para o selo Tortoise.
- **#20:** avaliar o Sweeping Squirrel como segundo consumidor do ingest. É só avaliação, sem acoplamento.

O entendimento, com 4 entregas (M1 a M4) e as suposições P1 a P3, foi aprovado pelo usuário no chat em 2026-12-07.

## 2026-12-07 — Aprovação do plano

O usuário, que neste projeto faz o papel de cliente, aprovou o plano no chat em 2026-12-07 ("plano aprovado").

## 2026-12-07 — Respostas do formulário r1 (pelo usuário, no chat)

- **P2:** o ADR-0003 está aceito.
- **P4:** "NADA de MOCK": o binário publicado é o real, com `--features candle` e busca semântica. Não se gasta tempo publicando binário `mock`.
- **P3:** o usuário não sabe o formato. O PM confere no keen-platypus como está o finding-set (#321) e se ele está na fila de plans ou de issues.
- **P1:** sem resposta; vale a suposição.
- **P3:** conferido pelo PM no keen-platypus (KP#321 aberto; schema `kp-finding.v1` existe no main do KP). A M3 parte desse schema.
- **P5:** o padrão da CLI vira `candle`; o mock fica só para os testes ("esse pode ser mock", usuário, no chat, 2026-12-07).

## Respostas de 2026-12-08

- **Pa:** a suíte de retrieval da M5.1 (#56) pode usar as notas reais do operador: sim ("Claro q pode usar minhas notas reais", pelo usuário, no chat, 2026-12-08).
- **Pc:** a 2ª fatia da suíte NÃO usa notas privadas do operador (vault ou memória), porque o repo é público; usa texto pt-BR público (ex.: `*.pt_BR.md` de DataBoar/data-boar e FabioLeitao/hitl-review-graph) com atribuição e licença conferidas, ou texto sintético (pelo usuário, via Owl, 2026-12-08).
- **Pd:** M5.1 fecha sem trocar o modelo padrão; README recomenda o e5 para pt-BR com a tabela medida; q021 vai para a M5.2 (#60); lint-here 0 antes do PR; lacunas de truncamento e pooling registradas (pelo usuário, via Owl, 2026-12-08).
