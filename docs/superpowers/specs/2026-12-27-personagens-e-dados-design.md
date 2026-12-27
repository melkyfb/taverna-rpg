# PR #2 | Fichas e dados por campanha

Opção C escolhida. Detalhes propostos para aprovação. A primeira entrega mantém a mesa solo local e a cena da chave. O jogador cria e edita uma ficha, consulta as chances, rola dados e retoma a partida sem mudar a conta de um teste antigo.

## Escolha da campanha

Uma ficha clássica universal favoreceria o D20, mas levaria seis atributos ao jogo narrativo. Uma ficha simplificada universal perderia distinções como Inteligência e Sabedoria. Cada campanha escolhe um dos dois conjuntos abaixo ao salvar sua primeira ficha. A escolha fica fixa após confirmação. Criar outra mesa permite experimentar o outro sistema. Conjuntos personalizados ficam para depois.

| Sistema | Atributos | Valores iniciais e edição |
| --- | --- | --- |
| D20 clássico | Força, Destreza, Constituição, Inteligência, Sabedoria e Carisma | 10 em cada um, editáveis de 1 a 20. Modificador igual ao piso de (valor − 10) / 2. |
| Narrativo 2D6 | Corpo, Agilidade, Mente e Espírito | 0 em cada um. Editar diretamente de −2 a +3. |

## Experiência na mesa

Na cena existente, oferecer Mesa, Ficha, Dados e Histórico. Em celular, empilhar os controles e manter a ação principal acessível. Sem ficha, preservar a interação com a chave e oferecer "Criar ficha". Mostrar os atributos correspondentes à seleção antes de confirmar. Nome e classe ou papel obrigatórios. Nível inicial 1, HP inicial 10/10, ouro 0. Edição livre dos atributos dentro dos intervalos, sem compra por pontos. Validar nível e HP máximo positivos, HP atual entre zero e máximo, ouro inteiro não negativo. Alterar HP, ouro ou condições exige prévia do antes e depois e confirmação. Não inferir morte automática. Exibir o inventário a partir da custódia existente.

Habilidades podem conceder vantagem em testes D20 quando o jogador indicar a aplicabilidade. Condições têm nome e ajuste D20 de estado. O jogador seleciona as aplicáveis, e o servidor consulta os valores salvos. A chave não concede bônus. No narrativo, condições e habilidades são descritivas nesta entrega. Sem combate, automação por IA ou novos equipamentos.

## Resolução

- D20 usa dificuldade inteira de 1 a 30, inicialmente 10. O sucesso normal exige total maior ou igual à dificuldade. 1 natural sempre falha crítica e 20 natural sempre sucesso crítico. Vantagem e desvantagem usam dois dados independentes, respectivamente maior e menor. Empate mantém o primeiro. O jogador pode marcar vantagem ou desvantagem manual da cena, com justificativa registrada além das habilidades selecionadas. Fontes opostas se anulam, fontes iguais não acumulam dados.
- Somar por categoria e limitar em módulo reputação 3, preparação 3, posição 2, equipamento 5, estado 5, ajuda 2 e conhecimento 2. Registrar valor bruto, aplicado e excedente. Limitar a soma situacional a ±8 antes de incluir o atributo. Entradas manuais identificadas para circunstâncias da cena. Estado e equipamento vêm de fontes registradas, sem duplicar IDs.
- 2D6 usa soma de duas faces mais o modificador escolhido. Até 6 é falha com consequência, 7 a 9 é sucesso com custo e 10 ou mais é sucesso completo. Sem críticos, vantagem ou dificuldade D20. Não aplicar dano ou custo automaticamente.
- Prévia sem sorteio, calculada pelo mesmo motor Rust que resolve o teste. Enumerar 20, 400 ou 36 combinações. Exemplo de D20 com modificador zero contra dificuldade 9, chances de 60%, 84% e 36% nos três modos.
- Rolagem rápida disponível mesmo sem ficha. Identificar no histórico como avulsa, sem sistema. Permitir um D4, D6, D8, D10, D12, D20 ou D100 sem teste de atributo. Exibir faces, descarte quando houver, conta e resultado em cartões de dados acessíveis. O visual só revela o resultado do servidor. Reservar a simulação física 3D para uma entrega de apresentação separada.

## Exemplo na cena da chave

Oferecer um teste opcional para investigar os riscos na porta do porão com Inteligência ou Mente. A ação de pegar a chave continua livre. Na demonstração, usar desfechos escritos previamente. Em sucesso, reconhecer a marca de uma guilda. Com custo, reconhecer a marca e alertar alguém atrás da porta. Na falha, ouvir um trinco sem identificar o símbolo. Exibir a conta e o resultado junto do desfecho em um único bloco confirmado. Enquanto ele não estiver disponível, mostrar aviso neutro e omitir a rolagem da busca e do histórico. Registrar o texto do desfecho no evento, sem efeitos de combate.

## Persistência e falhas

Manter a identidade da sessão e o controle de titularidade da campanha. Acrescentar migração idempotente para fichas, comandos e rolagens com chaves compostas por campanha. O ator existente recebe a ficha. Mesas antigas só escolhem sistema quando o jogador salva a ficha. Não alterar os eventos antigos nem fabricar ficha no replay. Preservar a fila de pedidos de item. Usar comandos próprios para ficha e dados porque requests exige item.

Ao preparar o teste, o servidor valida a versão usada na prévia, congela a conta e sorteia as faces uma única vez, com distribuição uniforme e sem seed do usuário. Armazenar resultado privado e retornar apenas ID e conta. Um teste pendente por campanha. Mostrar "Rolar" ou "Retomar teste" sem enviar faces ocultas ao cliente. Bloquear alterações de ficha e outras ações enquanto houver teste pendente. Não iniciar teste durante ação de item pendente. Recarga recupera o teste em aberto. O clique do titular revela e registra o resultado em uma transação. Rolagem rápida avulsa cria e revela na mesma operação. Nenhuma rota pode substituir um teste pendente por rolagem rápida.

Bloquear a linha de campanha. Verificar titularidade e repetição por ID e conteúdo antes da versão. Repetição idêntica devolve o resultado registrado. Conteúdo divergente ou versão obsoleta retorna conflito. Gravar uma versão por evento confirmado. Adicionar eventos para criação e alteração de ficha e revelação de dados. Atualizar o replay para reconhecer esses tipos e manter a custódia. Não publicar valores secretos na projeção, no histórico ou nos erros. Guardar no histórico o nome do atributo, versão das regras, fontes, faces, descartes, dificuldade quando aplicável, total e resultado como eram no momento da rolagem.

## Critérios de aceite

1. Abrir banco do PR #1 com a chave recolhida, criar ficha e editar HP. Conferir chave e ficha após reinício e reconstrução.
2. Testar limites de HP, ouro, atributos, piso negativo, bônus e críticos. Conferir as três probabilidades D20 e os 36 pares de 2D6, inclusive os limites 6/7 e 9/10.
3. Preparar teste, recarregar, negar outra sessão e confirmar em duas abas. Exigir uma revelação e um único evento. Reenviar o mesmo ID após perder a resposta.
4. Editar atributo depois da rolagem. A conta antiga continua idêntica. Testar todos os dados rápidos e recusar faces enviadas pelo cliente.
5. Conferir navegação por teclado, resultado legível sem animação, celular e desktop. Reexecutar a suíte da chave.

A implementação escolhe os nomes de rotas, a biblioteca de aleatoriedade e a divisão dos componentes. Os valores iniciais, o bloqueio do sistema e a apresentação em cartões são decisões propostas nesta revisão.
