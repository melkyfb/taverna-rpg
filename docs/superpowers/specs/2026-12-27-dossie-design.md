# PR #6 | Preparar a aventura

Estratégia híbrida aprovada. Proposta de escopo para a primeira geração de aventuras, com base nas seções 3 e 9 e nas regras do modo infantil do PDF v1. Complementa o painel do PR #4 e a conexão Docker do PR #5.

## O que o jogador verá

Numa campanha própria com ficha, a mesa oferece **Preparar aventura**. Criar a campanha, abrir a biblioteca ou instalar a atualização não gera uma aventura. A demonstração da chave continua isolada. A preparação termina com o selo **Aventura preparada pelo Mestre**. A primeira cena e o texto livre pertencem ao próximo incremento.

A revisão antes do início mostra modo, modelo, dados enviados e até cinco chamadas de geração por preparação sem falhas. O botão **Confirmar e preparar** autoriza esse lote para aquela campanha, modelo e versão de configuração. Docker externo e remoto exibem aviso de possível cobrança e processamento por terceiros. O jogador pode voltar sem chamar o provedor. Mock usa dados de teste determinísticos identificados como simulação, sem rede. Não substituir uma aventura real por dados simulados.

O painel mostra número da etapa e progresso sem títulos da trama. Sair da página não interrompe o trabalho. Uma falha mostra a etapa e o motivo resumido. **Retomar** pede confirmação das chamadas restantes e não refaz uma etapa validada. Uma campanha com dossiê pronto nunca inicia outro automaticamente.

## Alternativas

A opção de improvisar tudo compromete a continuidade das pistas. Um roteiro fechado antecipa escolhas do jogador. Na opção híbrida escolhida, o Mestre prepara causas, personagens e consequências possíveis. Uma missão recusada não bloqueia a mesa. O motor continua responsável por efeitos e decisões mecânicas.

## Seis etapas persistidas

| Etapa | Resultado que o servidor valida |
| --- | --- |
| 1. Premissa | Conflito, motivação, antagonista ou força motriz, desfecho possível sem intervenção. Respeitar fatos fornecidos e não decidir pelo jogador. |
| 2. Arco | Três ou quatro marcos com critérios observáveis, ordem e vínculos com a ameaça. |
| 3. Missões | Três a cinco missões secundárias com conflito, responsável, local, estado inicial oculto e recompensa em ouro positivo definido no sistema. Não creditar a recompensa durante a preparação. |
| 4. Pistas | Duas ou três pistas por missão, com condições e local possível de descoberta. |
| 5. Mundo | Locais ligados entre si, elenco com motivações e perfis por papel, ameaça com indicador de avanço. Resolver referências provisórias das etapas anteriores. Não colocar companheiros planejados na cena. |
| 6. Validação e selo | Sem chamada ao modelo. Validar unicidade, referências, contagens, recompensas, versão, público e integridade do conjunto. Persistir as entidades ocultas e o selo atomicamente. |

Em modo infantil, usar três marcos, indicador de três segmentos, poucos locais e personagens simpáticos. Proposta de uma missão leve com duas pistas. Preparar um arco breve, sem combate, morte, terror ou violência gráfica, com final feliz. Usar modelos de conteúdo apropriados, validação e rejeição conservadora de respostas incompatíveis. Não apresentar uma verificação automática como garantia editorial.

## Contrato com o modelo

Usar GM_MODEL e o adaptador já selecionado. Separar geração de aventura dos testes de 64 tokens do painel. Solicitar JSON por etapa, limitar tamanho e validar campos, tipos, enums e referências no servidor. Nunca executar instruções ou comandos vindos do modelo. Os identificadores canônicos pertencem ao servidor.

Enviar somente os campos necessários da campanha (incluindo premissa, ambientação, tom e faixa de público), nome, papel e habilidades do protagonista, participantes planejados e o mínimo das etapas anteriores. Excluir chaves, identificadores de sessão, outras campanhas, notas privadas e histórico de diagnósticos. Tratar texto do jogador como dados. Não registrar prompts nem respostas brutas em logs.

Proposta inicial de até 2.048 tokens de saída por chamada, ajustável por DOSSIE_MAX_TOKENS. Prazo por chamada dado por AI_TIMEOUT_SECONDS. Limite separado DOSSIE_DAILY_LIMIT de dez tentativas reais por instalação e dia UTC, incluindo falhas. Reservar cada chamada antes do envio. Se a cota acabar, pausar até a renovação. Não alterar AI_DAILY_TEST_LIMIT. Exibir tokens conhecidos e consumo incompleto sem estimar dinheiro. Não repetir geração automaticamente. A retomada pode cobrar novamente a etapa interrompida mesmo que o provedor tenha processado a requisição anterior.

## Estado, privacidade e falhas

- Vincular um dossiê à campanha e um registro a cada etapa. Guardar estado, versão das entradas, modelo, configuração, tentativa, prazo da reserva, token de posse e conteúdo validado no servidor. Separar métricas de diagnóstico do uso de aventura.
- Autorizar por X-Session e titularidade. Uma rota de estado retorna só progresso, modo, situação e erro seguro. O início e a retomada usam ID de pedido, revisão da configuração e versão da campanha. Mesmo pedido e conteúdo devolvem o estado. Rejeitar conflitos e não iniciar se houver teste ou ação pendente.
- Capturar a versão das entradas narrativas. Bloquear mudanças de ficha e participantes durante execução. Se as entradas relevantes mudarem enquanto o trabalho estiver pausado, explicar a divergência e oferecer reinício do rascunho com confirmação específica. Um dossiê selado não é descartado por edição de ficha.
- O worker reserva uma etapa em transação curta. Chama o provedor fora da transação. Só confirma se a reserva estiver válida e a versão corresponder. Uma reserva expirada vira interrupção retomável. Resposta tardia não pode gravar. Se o processo reiniciar, preservar as etapas completas e exigir nova confirmação antes de enviar conteúdo ao provedor. Nunca trocar o destino de um rascunho silenciosamente.
- Somente o evento público de preparação concluída entra no histórico e no replay público, sem trama, respostas privadas ou nomes ocultos. A biblioteca, projeções, busca, erros, logs e eventos públicos nunca incluem o conteúdo do dossiê.
- **Escudo do Mestre (contém spoilers)** exige ação explícita do titular e confirmação inline antes de buscar qualquer segredo. A confirmação não substitui a autorização do servidor. Não armazenar conteúdo no navegador após fechar. Permitir inspecionar e editar missões, marcos e pistas com validação, controle de versão e histórico privado de revisões. A identidade local continua experimental. Não há separação forte entre pessoas que compartilham a mesma sessão.

## Regras de recuperação propostas na revisão

- O modo mock mantém uma prévia separada. Exibir “Simulação concluída” sem selo definitivo, evento de mundo ou bloqueio de geração real. Nunca enviar a prévia ao provedor real.
- Se a validação final falhar por inconsistência entre etapas, indicar a primeira etapa inválida sem spoilers. Oferecer “Corrigir a partir da etapa N” com prévia do número de chamadas. Só após confirmação invalidar essa etapa e as dependentes, mantendo as anteriores. Falhas transitórias do banco repetem apenas a validação local.
- Se mudar apenas a revisão de execução, confirmar a retomada mantendo os dados validados. Se mudar modo, endereço do provedor ou modelo, exigir reinício explícito do rascunho sem repassar as saídas anteriores ao novo destino. Comparar a identificação do destino apenas no servidor, sem revelar URLs nem persistir credenciais.

## Critérios para revisão

1. Criar campanha e recarregar sem gerar nada. Recusar demonstração, campanha sem ficha, sessão alheia e configuração inválida.
2. Simular duplo clique e duas abas. Confirmar uma única execução. Interromper na etapa 4 e retomar preservando as três primeiras. Rejeitar a resposta atrasada anterior.
3. Verificar cota esgotada, troca de configuração, tempo excedido, JSON inválido e referências ausentes. Nenhuma falha deve selar uma aventura incompleta.
4. Procurar segredos sentinela em todas as respostas públicas, no histórico reconstruído e no painel. Abrir o Escudo somente após confirmação. Recusar atualização concorrente obsoleta.
5. Validar modo infantil e adulto, persistência após reinício, teclado e celular. Rodar regressões dos PRs anteriores. Usar simulação e provedor HTTP de teste sem chamadas pagas.

Ficam para depois a importação retroativa, histórias paralelas, substituição de dossiê selado, avanço dos relógios e execução das recompensas. A implementação escolhe rotas, nomes internos e organização dos componentes.
