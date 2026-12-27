# PR #3 | Minhas campanhas

A estratégia narrativa híbrida foi escolhida. Esta proposta cobre a biblioteca local, a criação e a retomada de campanhas. O jogador deve poder preparar uma aventura própria sem herdar a história de teste.

## Alternativas e limites

Improvisar tudo reduz a preparação, mas dificulta manter pistas coerentes. Escrever a história inteira antes da primeira ação dificulta reagir às escolhas. Na estratégia híbrida, o Mestre preparará em segredo conflitos, personagens e pistas. O rumo da aventura dependerá das decisões do jogador.

Nesta entrega, salvar a premissa e as preferências não chama um modelo. A conexão por .env entra no PR #4, o dossiê retomável no #5 e a narração livre no #6. Não produzir texto falso de IA, cenas automáticas, spoilers ou botões de geração inoperantes. Configuração de tom, público e dificuldade é apenas preparação para o Mestre.

## Experiência proposta

- A página inicial mostra **Nova campanha**, **Minhas campanhas** e uma seção separada de **Demonstrações**. Abrir a página nunca cria dados. Sem campanhas, explicar como criar uma ou testar A Chave da Taverna.
- Cada cartão mostra nome, gênero, sistema, estado, última abertura e ações **Detalhes** e **Continuar**. Ordenar pela última abertura com desempate por ID. Detalhes permite conferir premissa, preferências e participantes. Nomes repetidos são permitidos. Não excluir nem sobrescrever campanhas.
- Em **Nova campanha**, preencher nome, gênero, ambientação, tom, público, dificuldade, sistema e premissa. Nome obrigatório após remover espaços, até 80 caracteres. Gênero e tom editáveis até 60, inicialmente fantasia e aventura. Ambientação opcional até 500 e premissa opcional até 2000. Público infantil ou adulto e sistema D20 ou 2D6 exigem escolha explícita. Dificuldade fácil, normal ou difícil, inicialmente normal. Mostrar resumo antes de confirmar. Voltar preserva o rascunho na tela. Cancelar não grava.
- Permitir cadastrar participantes por nome e papel (jogador local ou companheiro), inclusive deixar para depois. O primeiro jogador local é o protagonista. Neste PR, somente ele tem ficha jogável. Exibir outros participantes como planejados, sem gerar fichas, turnos ou presenças fictícias. A ficha pode ser criada sem lista prévia. Usar o nome do protagonista na ficha e refletir edições na lista. Não inventar biografia.
- Ao concluir, abrir a mesa com **Criar ficha** e inventário vazio. O sistema já está fixado. Depois de salvar a ficha, mostrar **Ficha pronta · Aventura ainda não preparada**. Permitir dados avulsos e testes comuns, preservando os controles e o histórico do PR #2. Nunca mostrar a chave, a porta ou o salão da demonstração.
- **Minhas campanhas** volta à biblioteca. Usar rota por ID no fragmento da URL, por exemplo `#/mesa/<uuid>`. Recarregar continua na mesma mesa. Alternar de campanha não cancela teste pendente. Confirmar antes de sair com alterações manuais não salvas. Em celular, empilhar campos e cartões. Garantir foco por teclado e erros associados aos campos.

## Dados e compatibilidade

Manter a identidade local X-Session do navegador. Não prometer acesso entre dispositivos. Cada leitura e escrita exige o titular. IDs desconhecidos e alheios retornam o mesmo 404. A lista nunca traz faces pendentes, dossiês, payloads de eventos ou credenciais.

Adicionar tipo de campanha, metadados e última abertura mediante migração idempotente. Classificar as mesas anteriores como demonstrações e distingui-las por sufixo de ID. Preservar seus IDs, fichas, rolagens, pedidos, custódia e eventos. Na ausência de data antiga, não fabricar uma data histórica. Listar todas as mesas do titular, inclusive as que já não estão indicadas em localStorage.table. Ignorar o ponteiro antigo na página raiz, mantendo a identidade e os pedidos de recuperação vinculados ao ID.

GET /api/campaigns lista resumos. POST /api/campaigns com tipo explícito cria campanha ou demonstração. Manter o POST legado sem corpo de configuração como atalho da demonstração para os testes antigos. A interface sempre informa o tipo. Repetir uma criação com o mesmo identificador e conteúdo retorna o mesmo ID. Reutilizar esse identificador com conteúdo diferente gera 409. O cliente conserva o identificador durante tentativas após falha. GET /api/campaigns/{id} retorna a projeção autorizada. Registrar abertura separadamente, sem alterar a versão do mundo.

Para campanhas reais, criar em uma transação a campanha, metadados, participantes e um evento inicial de configuração sem texto narrativo. O ator técnico da ficha pode existir sem local até a primeira cena. Permitir room nulo neste caso. Não criar sala, item nem custódia artificiais. Adaptar leitura e replay para reconhecer o novo evento e retornar inventário vazio mesmo sem linhas de custódia. O histórico de configuração é distinto da história narrada. Preservar replay legado. Impedir no servidor a ação da chave, testes com door=true e ficha de outro sistema em campanha real. Demonstrações mantêm regras antigas.

Em **Detalhes → Participantes**, permitir adicionar jogadores e companheiros depois da criação, usando as mesmas validações. Exigir nome de 1 a 80 caracteres após remover espaços. Se já existir ficha sem cadastro prévio, seu titular ocupa a vaga de protagonista. Cada inclusão usa ID de pedido e versão esperada, grava um evento de configuração e atualiza a lista atomicamente. Repetir o pedido não duplica participantes. Bloquear mudanças durante teste pendente. Não permitir substituir o protagonista, remover participantes ou editar a lista de uma demonstração.

## Aceite

1. Perfil novo abre a biblioteca vazia duas vezes sem criar mesas. Cancelar o formulário não persiste dados.
2. Migrar duas mesas antigas, uma com chave e outra com teste pendente. Recuperar ambas na biblioteca e confirmar o teste uma única vez.
3. Criar campanhas D20 e 2D6 em abas distintas. Simular resposta de criação perdida. Verificar uma campanha por pedido e nenhum vazamento entre mesas.
4. Conferir ficha, inventário, histórico e replay sem itens. Tentar injetar a chave, a investigação e uma ficha incompatível pela API. Nenhuma alteração deve ocorrer.
5. Validar outro titular, limites de entrada, navegação móvel, teclado, recarga, retorno à lista e testes do PR #2.

A implementação decide nomes internos, índices, organização dos componentes e apresentação visual. Este PR não inclui exclusão, importação, edição da premissa após criação ou gerenciamento de turnos de grupo.
