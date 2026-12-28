# Mundo dinâmico na mesa solo

Uma ação como “procuro uma padaria para trabalhar” pode revelar uma saída, moradores e uma oportunidade. O jogador decide se entra, com quem conversa e se aceita a missão. Retornar deve mostrar a mesma padaria e preservar lembranças, pistas e recompensas.

## Alternativas

A criação explícita pelo jogador oferece controle, mas exige que ele também construa o cenário. Confirmar cada expansão separa a decisão do texto da ação e acrescenta interrupções. A opção C aprovada permite que o Mestre expanda o mundo a partir da ação natural, com validação do motor e controle das chamadas.

## Comportamento proposto

O Mestre pode sugerir uma expansão na própria resposta de exploração. O motor registra uma ligação de ida e volta, até dois personagens, uma facção, um antagonista com objetivo próprio e uma missão opcional com duas pistas alcançáveis. São limites por ação. Elementos com a mesma identidade devem ser reutilizados. O diário registra lugares descobertos e as saídas locais. Objetivos privados permanecem no estado reservado do Mestre. Planos orientam a geração de novos acontecimentos sem processar turnos em segundo plano.

O servidor controla IDs e vínculos. A partida mantém a revisão inicial do Caderno e acrescenta descobertas na cópia de jogo. Campanhas antigas mantêm os índices, progressão, inventário e rotas existentes. Uma ação custa no máximo a chamada de narração já autorizada para essa fase. Nenhuma geração ao abrir a lista de locais ou atualizar a página. O modo infantil usa conteúdo de catálogo. O simulador deve exercitar o fluxo completo.

## Limites

Sem implantação AWS, combate, comércio, agentes autônomos, simulação de calendário ou novo arco. A expansão não pode revelar locais secretos, transformar menções em testemunhos, conceder recursos nem avançar o enredo por conta própria. Testar retomada, falha e repetição da ação sem efeitos duplicados.
