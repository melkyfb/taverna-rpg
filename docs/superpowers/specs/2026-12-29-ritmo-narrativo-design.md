# PR 20 — Ritmo narrativo do Mestre

## Experiência

A escolha aprovada é híbrida. O jogador escolhe o estilo por campanha e o Mestre ajusta o tamanho à cena. Imersivo é o padrão, inclusive ao ler campanhas sem preferência. O tom continua definindo o clima da história.

Decisão proposta para a interface — colocar “Estilo de narração” junto ao tom na criação e nos ajustes da mesa, fora da conversa. Mostrar uma frase de exemplo por estilo. O dono pode trocar entre turnos, com confirmação de salvamento ou erro visível. A troca vale na próxima geração, persiste ao reiniciar a partida e preserva histórico, ficha e Caderno. Rejeitar alteração durante geração ou resolução pendente. Validar no servidor os três valores de narrativeStyle na configuração e a titularidade. Não exigir migração dos registros atuais.

## Ritmo

Metas aproximadas em palavras para Imersivo. Nunca preencher espaço para alcançar um mínimo.

| Situação | Faixa |
|---|---|
| Abertura | 400–700 |
| Primeira chegada a cidade | 300–500 |
| Novo ambiente | 150–350 |
| Evento decisivo | 250–500 |
| Investigação | 100–250 |
| Rotina ou retorno | 100–200 |
| Ação simples | 40–100 |
| Troca rápida | 10–60 |

Proponho Equilibrado com cerca de dois terços e Conciso com um terço dessas faixas, mantendo as trocas rápidas iguais. O servidor usa o estado confirmado para distinguir abertura, local já visitado, resultado de teste, ação e destinatário. Na primeira chegada, o Mestre usa a descrição disponível para distinguir cidade de ambiente. Um deslocamento proposto não autoriza narrar uma chegada. Em caso de dúvida, preferir a ação imediata. Reservar evento decisivo para uma consequência relevante confirmada pelo motor. Perguntas breves têm resposta direta. Explicações pedidas podem ser desenvolvidas.

Decisão proposta para viagens sem teste — quando a confirmação local encerrar o turno sem narração, mostrar a opção “Descrever o local” no chat após a chegada. Só gerar se o jogador escolher essa ação, indicando o uso de IA. Não exigir o clique para continuar. Se o jogador seguir direto, priorizar a ação seguinte sem interrompê-la com uma descrição longa. A descrição usa a visita anterior ao deslocamento como referência e não repete o movimento nem concede efeitos. Se a chegada já tiver narração de resultado, usar essa resposta e dispensar o botão.

Na abertura, situar o jogador, mostrar algo em movimento e deixar uma decisão em aberto. Na chegada, descrever detalhes que ajudem a escolher caminhos. Em eventos, mostrar consequências perceptíveis. Em retornos, destacar mudanças. Usar parágrafos legíveis no chat. Manter as proteções do PR 19, a privacidade dos agentes e a separação de falas. Não inventar sucesso, escolhas, pistas ou gastos. Não gerar falas de vários agentes nesta entrega.

## Limites e validação

Aplicar ao Mestre com IA nas campanhas adultas, inclusive aos caminhos especiais de descoberta e resolução, respeitando seus contratos. Manter falas rápidas dos agentes, catálogo infantil e simulação determinística. Explicar a disponibilidade na interface. Eventos locais sem chamada continuam locais.

Proponho até 6000 caracteres na narração longa e 1500 nas trocas rápidas. Limitar o contexto recente por tamanho mantendo ação e fatos recentes, sem alterar o texto salvo. Revisar validações da resposta e renderização de parágrafos. Usar orçamento proporcional à cena, limitado por MESA_MAX_TOKENS. Propor padrão de 2048 para instalações novas, preservar limites explícitos e reduzir as metas quando necessário. Não modificar o .env existente. Nunca reenviar automaticamente nem salvar JSON truncado. Explicar que cenas maiores podem aumentar latência e custo.

Testar estilos e precedência de cenas, campanha antiga, persistência, acesso negado, alteração concorrente, respostas longas, limites menores, truncamento, repetição, privacidade, modo infantil e leitura em celular. Comparar uma abertura, um retorno e uma pergunta curta na mesma campanha fictícia. Validar sem chamadas pagas. Relógio, diálogos simultâneos, voz e imagens ficam fora deste PR.
