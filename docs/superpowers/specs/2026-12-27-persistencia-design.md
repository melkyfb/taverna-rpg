# Taverna RPG | Persistência híbrida e motor de regras

Abordagem C aprovada. Contratos abaixo propostos para revisão. Escopo do primeiro incremento local.

## Por que guardar eventos e estado

O jogador deve retomar a campanha após uma interrupção sem perder o resultado de um dado nem receber duas vezes o mesmo item. CRUD simples facilita leitura, mas exige construir histórico à parte. Reconstruir toda a campanha a cada consulta encarece a leitura de sessões longas. Escolhemos manter projeções relacionais atualizadas na mesma transação que grava eventos imutáveis. O histórico é a referência para reconstrução do mundo. Snapshots aceleram a leitura histórica. O controle operacional de pedidos e resultados ainda secretos permanece em tabelas próprias.

## Primeira demonstração

Em uma campanha solo de teste, um personagem pega uma chave que está no chão da sala. A ação exige presença e custódia livre. Gera um evento de transferência, sem sorteio, IA ou avanço de tempo. Repetir o pedido após uma interrupção deve devolver o mesmo resultado. Um novo pedido para pegar a mesma chave deve ser rejeitado. A criação da campanha registra os eventos iniciais, incluindo sala, personagem, item e custódia. A demonstração usa dados sintéticos, sem alterar campanhas reais.

## Contratos no PostgreSQL

Todos os identificadores de entidade são UUID. Cada tabela de domínio inclui campaign_id. Usar chaves compostas para impedir referências entre campanhas. Versões e sequências usam bigint. A sessão local identifica o titular no servidor. Verificar acesso antes de consultar pedidos ou devolver dados.

| Registro | Garantia |
| --- | --- |
| campaigns | Proprietário, sistema, ruleset_version, state_version e last_seq. Versão aumenta uma vez por transação que altera o mundo. Sequência aumenta por evento. |
| requests | Chave única (campaign_id, request_id), ator, hash da intenção normalizada com versão esperada, estado, resultado e vínculo com a jogada. |
| jobs | Trabalho, estado, prazo da reserva, tentativa e token monotônico. Uma reserva nova invalida o trabalhador anterior. |
| beats e events | Uma jogada agrupa eventos com sequência única por campanha, índice dentro da jogada, versão resultante, tipo, versão do esquema, versão de regras, dados, inverso e visibilidade. Proibir edição e exclusão pelo papel da aplicação. |
| characters, locations, items e item_custody | Uma linha de custódia por item único. Exatamente um personagem ou local, com FKs compostas. Criar item e custódia juntos. |
| rolls | Uma linha por teste com faces, descartes, modificadores, dificuldade, resultado congelado e data de revelação. Acesso interno até autorização. |
| snapshots | Campanha, última sequência, versão, esquema, estado protegido e checksum. Somente ao fim de uma jogada completa. |

A primeira migração cobre a demonstração. Adicionar rolls no incremento de testes com dados. Conhecimento, combate e missões terão projeções próprias. Valkey nunca determina o resultado de uma ação.

## Escrita e retomada

1. POST /campaigns/{id}/actions recebe request_id, expected_version e intenção tipada. Após autorizar, consultar a chave de repetição antes da versão. Mesmo ator e conteúdo devolvem o estado já registrado. Divergência retorna 409. Inserir pedido e trabalho atomicamente, tratando disputa pela chave única. Responder 202 para pendentes. GET /campaigns/{id}/requests/{request_id} devolve apenas o resultado autorizado.
2. O worker reserva o trabalho em transação curta e captura o token. Chamadas externas ocorrem fora da transação. A primeira demonstração dispensa modelo. O motor Rust puro recebe estado, ação, versão das regras e dados já sorteados. Produz eventos tipados ou uma rejeição. Aplicar os eventos é uma função determinística separada.
3. Na confirmação, bloquear a campanha e depois a tarefa. Validar token, prazo e versão. Trabalhador vencido não grava. Para a chave, versão obsoleta encerra o pedido em conflito, sem efeito. Uma proposta narrativa obsoleta pode ser regenerada apenas se a intenção continuar válida e sem alterar a decisão do jogador. Registrar rejeições no pedido sem avançar a versão.
4. Gravar eventos, projeções, versão, resultado do pedido, conclusão do trabalho e trabalhos derivados em um commit. Publicar pelo SSE somente o que a sessão pode ver após o commit. Se a confirmação se perder, consultar o pedido. Se o processo cair antes do commit, recuperar o trabalho após vencer a reserva.

## Dados e regras

O servidor persiste uma única conta por teste antes de gerar a consequência. Uma confirmação humana revela o resultado autorizado uma vez. Tentativas concorrentes reutilizam o registro. Nenhuma projeção pública expõe faces antes da revelação. Reproduzir eventos sem chamar IA, relógio ou gerador aleatório. Fixar a versão das regras por campanha. Adotar novas regras apenas por migração explícita. As faixas e modificadores de 2d6 ficam para a especificação de resolução. A primeira demonstração independe deles.

## Reconstrução e reversão

Proposta inicial de snapshot a cada 50 jogadas confirmadas, configurável. Capturar estado e sequência na mesma leitura consistente. Restaurar o último snapshot íntegro e compatível e aplicar eventos posteriores em ordem. Se inválido, tentar o anterior ou partir da criação. Se houver lacuna ou esquema desconhecido, interromper sem substituir a projeção ativa. Comparar estado em área isolada. Snapshots não substituem o backup de banco e mídias.

Reversão desligada por padrão. Quando habilitada, exigir autorização, prévia dos efeitos e confirmação vinculada à versão. Inicialmente reverter apenas um sufixo completo até um marco. Aplicar inversos em ordem reversa e registrar compensações e evento de reversão numa nova versão crescente. Invalidar pedidos, testes pendentes, tarefas e memórias afetadas sem excluir o histórico. Uma repetição do pedido invalidado informa a reversão. Se faltar inverso ou houver dependência incompatível, rejeitar o conjunto. Uma revelação já vista pelo jogador não pode ser apagada da memória humana.

## Critérios de aceite

- Enviar duas requisições concorrentes para pegar a chave na mesma versão. Confirmar um único evento de transferência e um único dono.
- Reenviar o pedido vencedor depois de perder a resposta. Conferir o mesmo resultado e versão. Alterar o alvo com o mesmo ID deve produzir 409.
- Interromper o worker antes do commit, renovar a reserva e tentar concluir com o token antigo. Só o novo token pode concluir.
- Recusar um item pertencente a outra campanha sem revelar seu estado.
- Reconstruir a sala desde a criação e desde um snapshot. Comparar as duas projeções com o banco após a transferência e após sua reversão.
- Nos incrementos seguintes, simular duas confirmações do dado, snapshot corrompido e rollback com inverso ausente. Exigir respectivamente uma revelação, recuperação pelo histórico e nenhuma alteração parcial.

A implementação escolhe bibliotecas de serialização, índices auxiliares e organização interna dos módulos. O primeiro marco termina com a transferência, repetição segura e reconstrução desde a criação. Snapshots periódicos, reversão e rolagens são incrementos posteriores.
