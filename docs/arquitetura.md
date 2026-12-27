# Anatomia de uma jogada

[Voltar à Taverna](../README.md)

## O selo quebrado

Uma mensageira entrega uma carta ao jogador. Só o guarda vê que o selo já estava quebrado. O mercador é citado na carta, mas está do outro lado da cidade.

| Personagem | O que pode recordar na cena seguinte |
| --- | --- |
| Mensageira | A entrega da carta |
| Guarda | A entrega e o estado do selo |
| Mercador | Nada sobre a entrega até que alguém lhe conte |

A unidade de memória é o fato. Duas pessoas presentes na mesma cena podem perceber detalhes diferentes. Por isso, o sistema precisa registrar quem teve acesso a cada fato.

## Fluxo planejado

```mermaid
sequenceDiagram
    actor J as Jogador
    participant A as API Rust
    participant P as PostgreSQL
    participant W as Worker
    participant M as Modelo
    J->>A: Pergunto ao mercador sobre a carta
    A->>P: Registrar ação e tarefa na mesma transação
    W->>P: Reservar tarefa e consultar fatos autorizados
    W->>M: Enviar pergunta e contexto do mercador
    M-->>W: Propor fala e efeitos
    W->>W: Validar referências e regras
    W->>P: Conferir versão e gravar uma única vez
    A-->>J: Publicar resultado autorizado via SSE
```

A pergunta pode revelar ao mercador que uma carta existe. O detalhe do selo continua restrito ao guarda. A busca filtra campanha, personagem e permissões antes de selecionar trechos por relevância. Resumos preservam a origem dos fatos. Em caso de conflito, vale o registro original.

## Decisões de engenharia

- **Um Mestre e agentes opcionais.** O Mestre interpreta figurantes. Personagens importantes podem usar agentes individuais. Se um agente demorar demais, o Mestre assume a fala com as mesmas restrições de conhecimento.
- **Transações curtas.** O worker espera pela IA fora da transação. Se a campanha mudar nesse intervalo, o motor reavalia a proposta antes de aplicar efeitos.
- **Recuperação após falhas.** O identificador da ação evita efeitos duplicados. O cliente retoma o fluxo de eventos a partir da última mensagem confirmada.
- **Infraestrutura local.** Docker Compose reúne Traefik, interface, API, worker, PostgreSQL e Valkey. O banco guarda o histórico. O cache pode ser reconstruído. A busca textual funciona sem embeddings.
- **Modelos configuráveis.** A primeira integração usará respostas simuladas. A configuração por `.env` permitirá escolher inferência local ou um provedor remoto explícito. Somente o worker receberá as credenciais.

## Como validar o desenho

1. Inspecionar o contexto do mercador durante a conversa e durante a substituição pelo Mestre. Nenhum dos dois deve receber o detalhe do selo.
2. Interromper o worker depois da reserva e reenviar a ação. O histórico deve conter um único efeito confirmado.
3. Desfazer a entrega e repetir a busca. O fato removido deve desaparecer mesmo que o índice vetorial ainda esteja desatualizado.
