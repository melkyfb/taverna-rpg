# Taverna RPG

**RPG de mesa solo com um Mestre de IA, campanhas persistentes e memória individual por personagem.**

> Um guarda viu o selo quebrado de uma carta. O mercador, do outro lado da cidade, só ouviu falar da entrega. Quando você interroga os dois, o que cada um pode contar?

Essa é a pergunta central da Taverna. O projeto explora como dar continuidade a uma história gerada por IA sem entregar segredos a quem nunca os descobriu. O jogador escolhe o que fazer, o Mestre propõe consequências e o motor de regras valida o que muda no mundo.

**Estágio atual** · Projeto de portfólio em fase de arquitetura. Ainda não há versão jogável. O primeiro marco é completar uma jogada local e retomar a campanha após reiniciar os serviços.

[Conheça o fluxo de uma jogada e os testes previstos](docs/arquitetura.md)

## Arquitetura proposta

```mermaid
flowchart LR
    UI[React + TypeScript] -->|Traefik| API[Rust + Axum]
    API --> DB[(PostgreSQL + pgvector)]
    API --> CACHE[(Valkey)]
    W[Worker Rust] <--> DB
    W --> AI[Mestre e agentes opcionais]
    W --> R[Motor de regras]
```

| Desafio | Decisão de projeto |
| --- | --- |
| Preservar a autonomia do jogador | Pausar a cena quando uma decisão humana estiver pendente |
| Manter segredos entre personagens | Filtrar os fatos autorizados antes da busca por similaridade |
| Evitar efeitos duplicados | Identificar cada ação e conferir a versão da campanha antes de gravar |
| Testar sem pagar por chamadas de IA | Executar a mesa em Docker Compose com respostas simuladas |

## Roadmap

- [x] Definir a arquitetura local e o papel dos agentes.
- [ ] Criar uma campanha e concluir uma jogada com o modelo simulado.
- [ ] Retomar a mesa após uma interrupção sem repetir efeitos.
- [ ] Integrar modelos configuráveis e validar a memória de cada personagem.
- [ ] Publicar uma demonstração jogável com uma aventura curta.

O MVP será desenvolvido localmente. A avaliação de hospedagem na AWS fica para depois da validação da mesa.
