# PR #7 | Primeira cena jogável

## Objetivo e alternativas

A mesa solo local deve permitir começar uma aventura, conversar, investigar e continuar após recarregar. A opção A oferecia narração livre com histórico, mas deixava o jogador sem sugestões. B acrescentava escolhas e falas de personagens, porém deixava os testes fora do fluxo. O usuário escolheu C para integrar os dados existentes e fazer o servidor validar consequências e continuidade.

O escopo cobre exploração e diálogo. Combate por iniciativa, economia, transferência de itens, recompensas, avanço de relógios, grupos paralelos, memória vetorial e AWS ficam para depois. Preservar a demonstração da chave e as campanhas existentes.

## Experiência proposta

1. Com ficha e dossiê selado, **Iniciar aventura** abre uma revisão com provedor, modelo, dados enviados e possível cobrança. Confirmar autoriza a abertura e as ações enviadas explicitamente nesta sessão de jogo. Reabrir a página recupera a cena sem chamada e pede novo consentimento antes do próximo envio. Mudança de destino ou modelo exige novo aceite antes de enviar contexto. Em mock, usar apenas prévia e histórico simulados separados, sem rede ou efeito na campanha real.
2. A primeira cena apresenta o lugar inicial, um acontecimento observável e uma decisão. O jogador vê falas identificadas de personagens presentes e duas a quatro sugestões. Selecionar preenche a escolha, OK envia. Digitar substitui a seleção. Aceitar texto livre de até 2.000 caracteres. Invalidar opções antigas ao aceitar a ação. Nunca agir pelo protagonista.
3. Uma ação simples recebe resposta direta. Para risco e incerteza, o Mestre propõe intenção, atributo, dificuldade, justificativa e consequências possíveis. A mesa exibe chances e ajustes com as regras da ficha. Permitir desistir antes de rolar, liberando a cena anterior. A confirmação sorteia uma vez, o jogador revela o resultado e o Mestre narra a consequência. Em 2D6 respeitar sucesso com custo. No D20 preservar críticos e vantagem. Sem rolagem para observação sem risco.
4. O histórico mostra narração, falas, ações, testes revelados e mudanças públicas em ordem. Ao retornar, mostrar a última cena e eventual ação pendente. Manter acesso por teclado, foco após envio, mensagens de falha e leitura em celular.

## Decisões propostas para o MVP

- Usar GM_MODEL no adaptador atual, inclusive para falas de NPCs. Uma chamada de abertura, uma por ação e até uma adicional após revelar um teste. AI_TIMEOUT_SECONDS, sem repetição automática. Proponho MESA_DAILY_LIMIT=50 tentativas reais por instalação e dia UTC e MESA_MAX_TOKENS=1024 por resposta. Reservar antes de enviar, separar das cotas anteriores e indicar tokens conhecidos e medições incompletas.
- O servidor fixa a revisão do dossiê ao iniciar e preserva essa versão durante a partida. Edições posteriores no Escudo ficam fora da partida em curso. O primeiro local é o de índice zero. Enviar apenas campos narrativos, ficha relevante, estado público, últimos seis turnos e elementos liberados para a cena. Manter segredos, credenciais, notas privadas e IDs de sessão fora do texto enviado. Tratar texto do usuário como dados. Evitar registrar prompts e respostas brutas.
- O motor mantém local, personagens presentes e pistas descobertas. Permitir deslocamento para local conectado, conversa com personagem presente e descoberta única de pista local. A IA propõe efeitos estruturados. O servidor valida referências, presença, condição de descoberta e resultado, recusando referências ocultas em sugestões. Como as condições do dossiê são texto, tratar toda condição como ambígua neste MVP. O servidor exige uma ação de investigação no local correto e uma referência a um trecho da ação. Antes de revelar, perguntar se o jogador quer investigar, sem mostrar a pista nem a condição privada. Se houver teste, usar a confirmação da rolagem como confirmação de investigação. A recusa encerra a proposta sem efeitos. O servidor insere a pista liberada na cena sem chamada adicional. Nunca modificar HP, ouro ou inventário por texto. Sem efeito válido, pedir reformulação ou retomada. A narração livre pode conter incoerências, e a projeção do servidor é a fonte de verdade.
- Para o público infantil, combinar opções de um catálogo revisado, duas ou três sugestões simples, texto livre tratado como intenção, dificuldade D20 de 5 a 8 e complicações leves. Não publicar texto livre do provedor nesse modo. O catálogo limita variedade e requer revisão adulta.

## Consequências propostas para revisão

Antes de sortear, vincular ao teste um efeito permitido de sucesso. Em sucesso, aplicar esse efeito uma vez. Em 2D6 com custo, aplicar o efeito e registrar uma complicação narrativa leve. Na falha, preservar local e pistas e oferecer outra abordagem. No D20, o sucesso crítico acrescenta um detalhe observável sustentado pela cena e a falha crítica acrescenta uma complicação narrativa. Nenhum crítico desbloqueia automaticamente outra pista. Custos e complicações ficam no histórico e no contexto dos próximos turnos, sem penalidade numérica. Após a revelação, o Mestre recebe o resultado e os efeitos já decididos pelo motor. Uma falha de narração não desfaz a jogada.

## Persistência e recuperação

Autorizar por titular e X-Session. Usar PostgreSQL, versão da campanha e ID único por pedido. Uma ação pendente por partida. Repetição idêntica retorna o estado, conteúdo divergente ou versão antiga gera conflito. Bloquear comandos concorrentes que alterem ficha, participantes ou dados durante uma ação. Vincular o teste ao turno e reaproveitar o motor de rolagem. Persistir o resultado antes de narrar.

Reservar trabalho com prazo e token em transação curta. Chamar a IA fora da transação. Validar JSON, limites, fase, versão e posse antes de gravar eventos e projeção atomicamente. Separar propostas privadas do histórico público. Em falha, expiração ou reinício, preservar a última cena e as fases concluídas. Retomar explicitamente só a fase pendente, avisando sobre cobrança. Descartar respostas atrasadas. O replay reconstrói o estado público sem IA nem novo sorteio.

## Critérios de aceite

- Testar abertura, diálogo, escolha substituída por texto, deslocamento e pista única com provedor HTTP local e mock.
- Cobrir D20 e 2D6, desistência, duas abas, duplo envio, recarga antes e depois da revelação e falha da narração após sorteio.
- Recusar acesso de outra sessão, JSON inválido, efeitos impossíveis, revisão obsoleta, resposta tardia e cota esgotada. Procurar segredos sentinela nas respostas públicas, logs e replay.
- Verificar modo infantil, separação entre prévia e partida real, teclado, celular e regressões da biblioteca, ficha, dados, dossiê e demonstração.

Rotas, tabelas, componentes e organização dos testes ficam a cargo da implementação.
