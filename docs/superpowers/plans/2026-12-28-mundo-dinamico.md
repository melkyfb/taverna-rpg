# Plano de implementação do mundo dinâmico

> Para execução, usar superpowers:executing-plans ou superpowers:subagent-driven-development e acompanhar os passos abaixo.

**Objetivo** — Descobrir uma padaria, voltar, conversar com seus moradores e concluir uma missão emergente na mesma campanha.

**Arquitetura** — Rust e PostgreSQL guardam a expansão no estado JSON versionado da partida. O Mestre propõe dados descritivos em uma resposta. O motor decide as referências e aplica a mudança de uma vez. React e TypeScript exibem somente dados públicos.

**Desenho aprovado** — [Mundo dinâmico](../specs/2026-12-28-mundo-dinamico-design.md).

## Restrições globais

Preservar IDs por posição nas listas, revisão do Caderno, isolamento por campanha, sessão e simulação. Manter as cotas, os controles de versão e o catálogo infantil. Sem chamadas externas durante os testes automatizados.

## Riscos de revisão

1. A partida antiga continua com a saída original e os NPCs conhecidos.
2. Um nome repetido não cria cópia nem denuncia morador oculto.
3. Falha, repetição ou duas abas não duplicam destinos e missões.
4. Falar com um personagem não compartilha a conversa privada com outro.
5. Recusar ou concluir uma missão opcional não bloqueia o desfecho principal.

## 1. Lugares e vínculos

- [x] Em src/ai/world.rs, escrever testes de ida e volta, reuso, destino oculto e partida sem dados de expansão. Rodar `cargo test world` e confirmar a falha inicial.
- [x] Registrar o módulo em src/ai.rs. Criar `world::public(g: &Value) -> Value` com descobertas e saídas visíveis, e `world::travel(g: &mut Value, id: usize) -> Result<(), S>` com verificação de adjacência. Manter a rota legada e gravar apenas ligações válidas.
- [x] Verificar os testes e registrar o conjunto de alterações em Git.

## 2. Proposta do Mestre e aventura emergente

- [x] Em src/ai/turn.rs e src/ai/world.rs, reproduzir expansão inválida, reenvio e entrada infantil fora do catálogo. Exigir estado intacto em caso de rejeição.
- [x] Implementar `world::expand(g: &mut Value, proposal: &Value) -> Result<(), &'static str>` sobre cópia temporária. Restringir a ações de exploração, validar textos, impedir referências arbitrárias e anexar lugar, elenco, facção, antagonista e missão com pistas ligadas ao local de origem e ao destino. Conservar dados privados no servidor.
- [x] Integrar no pedido e na validação de src/ai/turn.rs, com exemplo em simulação. Conferir o número de chamadas e a proteção do modo infantil. Executar `cargo test` e registrar em Git.

## 3. Presença, memória e progressão

- [x] Em src/ai/tests.rs, testar dois moradores, alvo ausente, confidencialidade, viagem de retorno, recusa, conclusão e crédito único. Verificar que os casos novos falham antes das mudanças.
- [x] Em src/ai/memory.rs, adicionar `present_all(g: &Value) -> Vec<Value>`. Em src/ai/scene.rs e src/ai/progress.rs, validar alvos presentes e destinos com o protocolo versionado da mesa. Preservar o interlocutor antigo e as lembranças. Usar os mecanismos atuais de diário, pistas, recompensa e fim do arco.
- [x] Rodar a suíte Rust com PostgreSQL descartável e conferir os testes de memória e progressão. Registrar em Git.

## 4. Mesa e verificação final

- [x] Criar tests/world.py e verificar o fluxo com a API em mock, incluindo recarga e reenvio do mesmo identificador.
- [x] Atualizar web/Scene.tsx e estilos para lugares, saídas e seleção de interlocutor. Reaproveitar web/Journal.tsx para as ofertas. Documentar o exemplo jogável e os limites em README.md.
- [x] Executar Clippy, build web, validação Compose, testes Rust, Python e Chromium em 390 e 1280 px. Verificar que o estado público não contém objetivos secretos. Registrar em Git e abrir o PR para revisão.
