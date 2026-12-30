# PR 21 — Cenas em grupo

## O que muda na mesa

Na opção híbrida aprovada, o Mestre coordena e cada personagem escreve a própria fala. Uma ação do jogador produz um turno com mensagens separadas em ordem de leitura. O jogador volta a ter a palavra ao fim da sequência. Não há conversa infinita entre agentes.

Exemplo fictício de uma primeira visita ao cais

> **Você** — Mostro o bilhete aos dois. Quem assinou?
>
> **Mestre** — A chuva borra as margens do bilhete. A assinatura continua legível sob a luz da lanterna.
>
> **Iara** — Conheço essa letra. É do vigia que esteve aqui ontem.
>
> **Bento** — Ontem? Ele partiu há três dias.
>
> **Iara** — Então alguém usou o nome dele.

As falas expressam opiniões ou relatos. Apenas o motor confirma uma pista ou muda o mundo. A cena termina sem escolher uma ação pelo jogador.

## Quando alguém entra na conversa

Proposta para campanhas adultas com IA, inclusive as existentes. Na primeira autorização da mesa, informar o teto efetivo e oferecer “Permitir falas em grupo” com o custo indicado. A escolha vale para a campanha na sessão da página e pode ser desativada entre turnos. Sem autorização explícita, conservar uma geração por envio. Preservar simulação, catálogo infantil e campanhas antigas sem registro confiável de presença. Usar respostas locais fictícias nos testes.

- Mensagem dirigida a um personagem continua individual. O destinatário responde uma vez, sem convocar o Mestre ou terceiros.
- Ao falar com o Mestre, uma abertura ou ação simples no mesmo local pode envolver personagens já presentes, inclusive companheiros. Um pedido ao grupo, uma reação relevante ou uma divergência justificam participação. Não preencher a cena com comentários obrigatórios. Ações breves e ambientes vazios continuam econômicos.
- Teste, risco, confirmação, viagem, descrição opcional de chegada, descoberta, introdução de personagem, resolução e efeitos mecânicos mantêm o fluxo atual. Uma pessoa recém-apresentada só participa a partir do próximo turno. Não alterar relógio, ouro ou ameaça pelas falas.

## Quem pode falar e o que pode ouvir

O Mestre entrega a narração normal e, opcionalmente, uma sequência de identificadores do elenco presente. O servidor fornece nomes e IDs públicos e valida o plano inteiro contra a presença no começo do turno. Não enviar aos agentes instruções privadas do Mestre, objetivos secretos ou o Caderno. Descartar o plano inválido sem perder uma narração válida. Preservar as verificações de repetição e segurança do PR 19 e o ritmo do PR 20.

Cada intervenção usa o modelo de personagem, perfil próprio, memória filtrada pelo ID e local, trecho público da ação do jogador e trechos públicos já aceitos neste turno. Um agente pode discordar do anterior. Respostas curtas de 10 a 60 palavras como meta, no máximo 1500 caracteres, sem comandos, efeitos, novos participantes ou marcação de outro locutor. Não inferir identidade pelo nome. O servidor determina o autor. Não apresentar uma fala como verdade confirmada.

Decisões de privacidade propostas após revisão

- O Mestre indica os trechos públicos da ação e da narração em campos separados. Validar como trechos literais dos respectivos textos e aplicar o filtro de segredos. Omitir pensamentos, intenções internas e informações exclusivas do jogador. Na dúvida, não enviar o trecho. Exigir ao menos um trecho público válido para convocar agentes. Nunca enviar a mensagem ou a narração completas por padrão. Na abertura não há ação do jogador.
- O primeiro agente pode receber esses trechos para gerar a fala, mas só registrar a ação pública na memória de testemunhas quando pelo menos uma fala de personagem for aceita e publicada. Sem plano, sem cota ou com falha da primeira fala, preservar o regime anterior de memória. Se o segundo agente falhar, manter a primeira fala e sua audiência. Não gravar conteúdo provisório nas memórias pesquisáveis.

Na cena em grupo, a parte pública da ação e as falas públicas são ouvidas pelos presentes desde o início, inclusive quem permaneceu em silêncio. Registrar autoria e testemunhas por identificador. Não copiar o histórico privado de um personagem para outro. Não compartilhar conversas dirigidas nem transformar retroativamente turnos antigos em conversas públicas. Manter a narração completa no registro do Mestre. Agentes recebem apenas a parte pública da cena em andamento e o que puderam ouvir.

## Limite e ordem das chamadas

Decisão proposta — MESA_MAX_CHAMADAS_POR_TURNO de 1 a 4, padrão 4. O servidor limita cada ação pelo menor valor entre configuração, permissão e cota disponível. Cada tentativa de geração, inclusive falha, conta para MESA_DAILY_LIMIT e para o consumo conhecido. A busca vetorial opcional continua separada e não deve ser repetida para cada agente. Exibir a estimativa máxima antes da autorização e o número real de gerações no turno. O teto não é uma meta de consumo.

1. Uma chamada do Mestre abre a cena. Sem plano, termina aqui.
2. Até três falas em sequência, no máximo dois personagens distintos. Admitir A, A–B ou A–B–A. Nunca o mesmo agente duas vezes seguidas. Cortar a sequência no limite disponível.
3. Para intercalar narração, permitir ao Mestre reservar uma intervenção final curta em vez da última fala. Exemplo com quatro chamadas — Mestre, Iara, Bento, Mestre. Só gerar o encerramento após as falas válidas, usando o que acabou de ser dito. Sem avançar o mundo, introduzir fatos secretos ou convocar novos agentes. Se faltar orçamento, voltar ao jogador.

## Integridade, falhas e apresentação

- Persistir um único turno com a ação uma vez, texto principal e lista ordenada de intervenções públicas. O chat e o replay exibem uma mensagem por locutor. Preservar leitura de turnos sem a lista. Incluir falas no orçamento de contexto recente de 9000 caracteres, com autoria e sem duplicar memória. Indexar cada intervenção com slot próprio. Manter recuperação de personagem restrita à narração inicial elegível.
- Exibir andamento no chat e bloquear duplo envio. Publicar o conjunto de uma vez. Antes de cada chamada, conferir reserva da cena, revisão, disponibilidade de cota e identidade da solicitação em transação curta. Renovar a validade por chamada, sem manter bloqueio do banco durante a geração. Contabilizar tentativas individualmente. Repetir o mesmo pedido não dispara novas chamadas.
- Falha inicial segue a pausa manual existente. Após uma narração válida, falha, timeout ou falta de cota encerra a sequência, conserva os trechos válidos e informa por que parou. Não cobrar nova tentativa automática. Salvar progresso provisório privado após cada resposta aceita para concluir o trecho válido em caso de expiração, sem publicar duas vezes. Uma campanha excluída, reiniciada ou uma revisão substituída invalida o trabalho antigo.
- Fora do escopo ficam voz, imagens, grupos em lugares diferentes, mensagens de outros jogadores humanos e alterações do relógio.

## Verificação

Provedor simulado com contagem e inspeção das requisições. Testar limites de 1 a 4, autorização desligada, diálogo dirigido, abertura, plano inválido, nomes iguais, pessoa ausente, reação de um segundo agente e réplica, encerramento opcional, fala com efeito proibido, segredo exclusivo, testemunha silenciosa, falha intermediária, cota concorrente, expiração, replay, reset e exclusão. Conferir chat móvel e desktop, turnos antigos e ausência de cobrança duplicada. Não usar dados reais de campanha nos testes.
