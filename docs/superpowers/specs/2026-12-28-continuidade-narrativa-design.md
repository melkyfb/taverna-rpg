# Continuidade narrativa e personagens em cena

## Objetivo

Permitir falar com alguém apresentado pelo Mestre na cena atual, inclusive em partidas já iniciadas. Evitar que a mesma narração seja registrada repetidamente quando nada muda. Preservar o Caderno, as regras de jogo, o histórico e os limites de memória.

## Abordagens

O cadastro automático por dados estruturados atende novas cenas, mas deixa de fora aparições antigas. O cadastro manual resolve casos antigos, mas exige intervenção em toda chegada. A opção híbrida escolhida combina cadastro automático validado com recuperação manual a partir da narração pública.

## Na mesa

Exemplo ilustrativo de uma narração sem cadastro automático

    Mestre
    Uma viajante de capa verde bate à porta.
    [Recuperar personagem]

    Trecho da narração   [viajante de capa verde]
    [Cancelar]  [Adicionar à cena]

    [Falar com viajante de capa verde]

Na cena atual e nos turnos anteriores desse mesmo local, o botão abre a narração em campo somente leitura com seleção de trecho ou digitação literal, inclusive no celular. Mostrar prévia, confirmar e atualizar os interlocutores. O jogador pode usar uma descrição sem saber o nome real. Se o personagem já existe ali, indicar o botão correspondente. Nenhuma mensagem é enviada automaticamente.

## Regras propostas

- Na abertura ou em uma observação simples do Mestre, a resposta pode incluir uma única aparição opcional. Usar como identificação um trecho literal de 2 a 60 caracteres da narração que descreve uma pessoa presente. O perfil público inicial é essa identificação. O servidor controla local e ID. Não conceder missão, recompensa, conhecimento privado ou mudança de lugar. O pedido ao modelo diferencia presença de mera menção. O servidor confere formato, trecho, segurança e duplicatas, sem inferir presença por análise semântica.
- Recuperação manual usa o índice do turno da partida atual e o trecho confirmado pelo jogador como declaração de presença. Servidor verifica titular, versão, sequência, revisão, estado pronto sem pendências e origem da frase no texto público do Mestre no mesmo local. Excluir falas, ações, pistas, resultados mecânicos e mensagens de sistema. Para registros antigos usar apenas narração identificável com segurança. Recusar dados desatualizados. A operação não chama IA nem exige nova rolagem.
- Reutilizar nome equivalente após normalizar caixa e espaços no mesmo lugar. Bloquear colisões em outros locais sem revelar onde. Limitar a quatro personagens adicionais por local. Não unir apelidos automaticamente. No modo infantil manter o catálogo, sem criação livre. Prever uma aparição fictícia no simulador adulto.
- Acrescentar ao elenco da cópia da partida sem reordenar IDs. Registrar a entrada uma vez, com testemunhas anteriores intactas e presença nova após a entrada. Manter o personagem ao sair, voltar e recarregar. Não reindexar o passado nem atribuir falas antigas. A conversa usa o sistema atual de memória dirigida. Reset remove as adições. A recuperação manual registra um turno de sistema e usa a persistência normal com proteção contra reenvio.
- Detectar repetição em observações livres do Mestre no mesmo local sem mudança de estado, comparando as três últimas narrações elegíveis desde a última viagem. Normalizar caixa, espaços e pontuação. Igualdade após normalização ou similaridade de Jaccard de pelo menos 0,85 entre conjuntos de trincas de palavras em textos com 20 palavras ou mais. Não comparar diálogo, viagem, descoberta, nova aparição válida, investigação, risco, intervenção ou resultado de dados. Priorizar a execução de ações explícitas do PR #15.
- Se repetir, não gravar turno ou memória duplicada. Preservar a ação em pausa com aviso específico e opções de retomar ou cancelar para agir de outra forma. Retomar inclui orientação para prosseguir a partir do último fato. Cada tentativa depende de confirmação e pode consumir cota. Nenhuma chamada adicional automática. Não inventar progresso. Se a aparição opcional for inválida, não cadastrar nem divulgar dados privados e manter as validações do texto.

## Verificação e limites

Testar com dados fictícios a entrada automática, recuperação no mesmo local, cancelamento, repetição, concorrência entre abas, isolamento de campanhas, memória antes e depois, retorno, reset e interface em 390 e 1280 px. Testar também respostas sem o novo campo e campanhas anteriores. Sem enviar campanhas reais. A implementação pode escolher a representação dos campos e a divisão entre módulos. Não inclui migração de NPCs entre locais, inferência de identidade por IA, edição retroativa, mudanças de provedor nem implantação na AWS.
