---
name: pr-epico-desenhos
description: Desenhos de um mesmo milestone vão num PR de épico só, não um PR por tarefa
metadata:
  type: feedback
---

Os desenhos de tarefas do mesmo milestone (ex.: M1.1, M1.2, M1.4) vão juntos num PR de épico só. Quando aparece um desenho novo do mesmo tema, ele entra no PR que já está aberto, em vez de abrir outro.

**Why:** o operador prefere PR de épico sempre que for viável, porque cada PR roda o CI inteiro e gasta cota. Em 2026-12-07 abri o #55 só para a M1.4, e o PM mandou trazê-lo para o #47 e fechar o #55.

**How to apply:** antes de abrir PR de desenho, rode `gh pr list --state open` e veja se já existe um PR `arq/…` do mesmo milestone. Se existir, entre nele com commit assinado por plumbing (`merge-tree --write-tree` + `commit-tree -S`, sem trocar o branch do clone).
