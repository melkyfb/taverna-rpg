# PR #8 | Memória individual dos personagens

## Objetivo e alternativas

Um segredo contado a Lia deve continuar disponível quando o jogador voltar a falar com ela, mesmo após muitos turnos. Teo só poderá recuperá-lo quando tiver sua própria fonte. O limite técnico é controlar o contexto enviado. Um modelo ainda pode inventar informações.

A opção A guardava fatos e testemunhas, com recuperação limitada ao histórico recente. B acrescentava busca textual persistente, útil para nomes e termos exatos. A opção C escolhida combina a busca textual do PostgreSQL com semelhança por pgvector quando disponível. Aumenta o trabalho de configuração e pode gerar custo adicional. Manter Rust, Docker local e PostgreSQL. OpenSearch, AWS, circulação automática de rumores, agentes autônomos e edição manual de lembranças ficam fora deste PR.

## Quem ouve o quê

- Identidade estável por campanha, partida real ou simulação, revisão fixada e índice do personagem no elenco. Nunca unir personagens pelo nome. Registrar por turno a presença efetiva antes e depois da ação. Nesta mesa solo propor mostrar **Em cena** com o personagem apresentado na abertura ou chegada. Remover o anterior ao mudar de lugar. Não inferir presença só pelo cadastro do local, por menção ou pela lista de companheiros.
- Separar **Agir** e **Falar com [nome]** antes de gerar texto. Conversar seleciona o destinatário e mantém o envio por OK. Em Agir, texto livre descreve uma intenção para o Mestre. Se parecer diálogo, oferecer a escolha do destinatário antes da chamada. O jogador também pode escrever falas diretamente no modo Falar. Sem destinatário presente, bloquear a fala. Ao trocar de cena, limpar seleção e recusar envio obsoleto.
- Cada fala confirmada gera um registro do autor e de quem efetivamente ouviu. Neste incremento a conversa é entre o protagonista e um NPC. Relatos continuam atribuídos a quem os contou. Não atribuir a quem ouviu conhecimento direto do fato relatado. Falas posteriores podem transmitir um relato de forma explícita. Nunca deduzir que alguém ouviu por aparecer citado.
- Ações digitadas, pensamentos, pistas particulares, resultados de dados e narração livre ficam no registro do jogador e do Mestre. Para NPCs, só registrar falas e eventos observáveis emitidos pelo motor, inicialmente chegada e saída presenciadas. O personagem da origem vê a partida, o de destino vê a chegada. Nenhum recebe o texto integral da ação de deslocamento.
- Excluir dossiê, propostas privadas, segredos não liberados, diagnósticos, credenciais e turnos pendentes ou cancelados. Em modo infantil, manter catálogo e não enviar falas infantis para geração de vetores externos.

### Retomada de partidas antigas

Proponho que a mesa antiga sem presença registrada comece sem ouvinte confirmado. Oferecer uma escolha local entre confirmar a presença do personagem já apresentado no lugar atual ou continuar a sós. Sem personagem conhecido, manter a conversa indisponível até a próxima apresentação. Registrar a escolha uma vez, vinculada à versão da cena, sem chamada ao modelo. A confirmação vale apenas para novas ações. Concluir primeiro qualquer teste ou ação pendente com as regras de recuperação existentes, sem atribuir testemunhas retroativamente.

## Separação dos contextos

Hoje o mesmo pedido usa seis turnos completos e pode gerar uma fala de NPC. A proposta separa a rota lógica de diálogo antes da chamada. Para ações, GM_MODEL recebe o registro público do jogador e retorna apenas narração, sem fala atribuída a NPC. Rejeitar respostas estruturadas de conversa nessa rota. Para fala, usar NPC_MODEL com a herança já configurada, uma chamada no lugar da chamada ao Mestre. Só aceitar fala do interlocutor, sem efeitos nem testes.

Montar a solicitação do NPC com seu nome e perfil público, lugar atual, mensagem dirigida a ele e lembranças autorizadas. Excluir premissa completa, histórico bruto, ficha privada, outras conversas e contexto do Mestre. Filtrar também os trechos recentes. Não compartilhar histórico de provedor ou cache entre interlocutores. Em caso de falha no filtro, não enviar contexto amplo. Preservar as cotas, consentimento, retomada e testes de dados do PR #7.

## Persistência e recuperação

1. Gravar fonte, trecho, autor, ouvintes, local, turno, tipo e vínculo com a ação na mesma transação que confirma o turno. Usar chave única por origem e fragmento. Uma repetição ou resposta atrasada não pode duplicar conhecimento. Reconstruir o índice local de forma idempotente com base nos turnos finalizados. Partidas antigas sem testemunhas explícitas alimentam só o jogador e o Mestre. Atribuir fala antiga ao próprio autor apenas quando identificado sem ambiguidade. Não reescrever o histórico.
2. Autorizar por X-Session e titularidade. Restringir campanha, modo, personagem e fontes permitidas antes de classificar ou limitar. Buscar a partir da mensagem atual. Usar texto em português e nomes, ponderar falas próprias e reservar espaço para contexto recente. Proponho até seis trechos deduplicados e 3.000 caracteres de memória por solicitação. Combinar as posições nas listas textual e vetorial, com desempate determinístico por recência e origem. Sem resultado relevante, usar apenas contexto recente permitido.
3. EMBEDDING_MODEL vazio desativa a semântica. Com modelo definido, usar o destino já configurado e sua rota compatível de embeddings. Não baixar modelos. Detectar disponibilidade da extensão vector sem tornar a aplicação dependente dela. Isolar vetores por destino, modelo, dimensão e versão do trecho. Validar tamanho, valores finitos e norma. Ausência, falha, tempo excedido, troca de modelo ou cota esgotada preservam a busca textual e a jogabilidade.
4. Proponho ativação explícita por campanha e sessão de página, com aviso de processamento e cobrança antes de enviar trechos ou consultas. Até uma requisição em lote por ação enviada, com consulta e até oito trechos pendentes já autorizados para aquele contexto. Não enviar fontes de outro interlocutor. Reutilizar vetores compatíveis. Sem indexação externa ao atualizar, recarregar, abrir o Escudo ou migrar. Sem repetição automática. Simulação sem rede. Proponho EMBEDDING_DAILY_LIMIT=50 tentativas por instalação e dia UTC, reserva transacional separada e prazo de três segundos. Mostrar uso, disponibilidade e degradação sem expor URL ou chaves.

### Cobertura da busca por significado

Proponho cobertura progressiva. A busca textual inclui todo o histórico autorizado desde a reconstrução local. A busca semântica alcança apenas trechos já vetorizados ou incluídos no lote atual. Mostrar a cobertura do personagem no Escudo. Priorizar no lote até quatro fontes com correspondência textual e preencher as vagas restantes pelas mais antigas ainda sem vetor, evitando que a chegada de novos turnos impeça processar as antigas. Testar paráfrases após a indexação da fonte e confirmar que o primeiro acesso a uma campanha longa respeita o limite de oito trechos.

## Escudo do Mestre

Após confirmação de spoilers, oferecer painel somente leitura por personagem, filtro textual e origem clicável com trecho, turno, autor, local e motivo do conhecimento. Mostrar estado vazio e distinguir autoria, relato ouvido e observação. Exibir apenas fontes conhecidas pelo jogador. Fechar apaga os dados da interface, restaura o foco e não modifica a partida. Não gravar memória no armazenamento do navegador nem expor trechos na biblioteca, em logs ou em mensagens de erro. A sessão local compartilhada mantém as limitações atuais.

## Aceite

- Contar uma frase sentinela a Lia, citar Teo sem presença dele, mudar de local e falar com Teo após mais de seis turnos. Inspecionar os pedidos ao provedor de teste, inclusive embeddings, e confirmar ausência da frase para Teo. Voltar a Lia e recuperá-la. Transmitir explicitamente o relato a Teo e confirmar a nova origem.
- Exercitar vazamento pelos turnos recentes, resposta de fala na rota do Mestre, personagem ausente, duas campanhas com nomes iguais, outra sessão, prévia e partida real. Testar reconexão, concorrência, cancelamento, reinício e reconstrução repetida de campanhas antigas.
- Comparar recuperação por nome exato e paráfrase com vetores controlados. Testar PostgreSQL com e sem extensão, modelo indisponível, dimensão inválida, timeout e cota. Nenhuma chamada paga nos testes.
- Verificar painel no celular e por teclado, origem, fechamento e regressões da mesa, dossiê, replay e dados.

Rotas, estrutura das tabelas, índices e pesos de classificação ficam para a implementação.
