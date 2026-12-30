# Taverna RPG

**RPG de mesa solo com um Mestre de IA, campanhas persistentes e memória individual por personagem.**

> Um guarda viu o selo quebrado de uma carta. O mercador, do outro lado da cidade, só ouviu falar da entrega. Quando você interroga os dois, o que cada um pode contar?

Essa é a pergunta central da Taverna. O projeto explora como dar continuidade a uma história gerada por IA sem entregar segredos a quem nunca os descobriu. O jogador escolhe o que fazer, o Mestre propõe consequências e o motor de regras valida o que muda no mundo.

## Testes em pull requests

O [workflow de pull requests](.github/workflows/pull-request.yml) compila a interface e verifica formatação, Clippy, testes Rust e os scripts Python de integração. Usa PostgreSQL 17 com pgvector, IA simulada e permissões de leitura. Um novo envio para o mesmo PR cancela a execução anterior.

## Biblioteca de campanhas

Em **Nova campanha**, escolha o sistema, o público e a dificuldade. Defina o gênero e o tom, acrescente uma premissa e revise tudo antes de confirmar. Em **Detalhes**, você pode adicionar participantes. O primeiro jogador local é o protagonista e tem a única ficha jogável desta versão. Abra **Dados** para testar os atributos.

As campanhas começam sem cena, itens ou história. Depois de salvar a ficha, prepare a aventura e confirme a abertura da primeira cena. Na biblioteca, o [painel de inteligência artificial](docs/ia.md) permite testar o simulador, Ollama ou um provedor remoto compatível. A biblioteca é vinculada ao perfil do navegador e ao endereço usado para acessar a mesa. Mantenha o mesmo endereço, inclusive o nome do host e a porta, para recuperar a sessão.

### Reiniciar ou excluir

- **Resetar campanha** fica disponível depois de iniciar a partida. Reinicia a aventura e limpa as memórias, as descobertas e o progresso de missões da partida real e da simulação. Preserva a ficha atual, inclusive o ouro, os participantes, as rolagens da ficha e o Caderno do Mestre. Os turnos anteriores deixam de aparecer na mesa e no histórico. O registro interno de eventos e o consumo de IA são mantidos.
- **Deletar campanha** exige digitar o nome completo. A exclusão permanente remove a campanha e seus dados do banco local, inclusive ficha, Caderno e histórico. Não afeta cópias de segurança nem dados já enviados a provedores externos. Demonstrações também podem ser excluídas.

## Demonstração · A Chave da Taverna

Selecione **Nova demonstração** ou continue uma demonstração anterior. Pegue a chave e recarregue a página para conferir o inventário. A narrativa desta cena é fixa.

### Experimente a ficha e os dados

1. Pegue a chave e abra **Ficha**. Escolha D20 clássico ou Narrativo 2D6, preencha nome e papel e salve. O sistema fica fixo para essa mesa.
2. Na **Mesa**, investigue a porta. Antes de preparar, confira as chances e os ajustes. No D20, uma habilidade aplicável concede vantagem. Uma desvantagem da cena pode anulá-la.
3. Escolha **Preparar teste** e recarregue a página. O servidor guarda a conta e as faces. Selecione **Retomar teste** e **Rolar** para revelar o resultado com a consequência.
4. Consulte o **Histórico**. Edite a ficha e confirme que o cálculo anterior continua intacto. A aba **Dados** também oferece dados avulsos sem ficha.

Uma mesa existente conserva a chave e recebe a ficha ao primeiro salvamento. O modelo de dados é atualizado automaticamente ao iniciar a API. Faça backup do volume antes de testar uma atualização. Não use a versão anterior da API para reproduzir os novos eventos.

### Executar com Docker Compose

Na raiz do projeto, use Docker com Compose v2 e crie o arquivo local apenas na primeira execução.

```sh
test -f .env || (umask 077 && printf 'DB_PASSWORD=%s\n' "$(openssl rand -hex 24)" > .env)
docker compose up --build -d
```

Abra [a mesa local](http://127.0.0.1:8080). Para parar, use `docker compose down`. Preserve o volume do PostgreSQL e o arquivo .env. A identidade local fica no navegador. Limpar os dados do site perde o acesso à mesa. As mesas das versões anteriores aparecem em **Demonstrações**. Use **Minhas campanhas** para trocar de mesa sem abandonar uma rolagem pendente.

### Executar diretamente para desenvolvimento

Com Node 22.16+, Rust estável recente e PostgreSQL local vazio em uma base dedicada, defina DATABASE_URL e execute na raiz:

```sh
(cd web && npm ci && npm run build)
cargo run --locked
```

A API serve a interface pelo mesmo endereço. O worker é uma tarefa Tokio no mesmo processo. Para esta única ação, a linha de pedido também guarda a reserva do trabalho e cada versão gera um evento. A consulta de resultado usa polling. A demo não exige modelos, cache nem credenciais externas. Use apenas no computador local. A autenticação é experimental.

### Verificar o painel de IA

Com **AI_MODE=mock**, abra **Inteligência artificial** na biblioteca, escolha uma função e teste a conexão e a geração. Para trocar de provedor, consulte o [guia de configuração e consumo](docs/ia.md). A configuração via .env é carregada pelo Docker Compose. Para execução direta com Cargo, exporte as variáveis no ambiente do servidor.

### Verificar

Com a mesa ligada, rode `python3 -B tests/rolls.py`, `python3 -B tests/campaigns.py` e `python3 -B tests/ai.py` em modo simulado. O teste cria campanhas sintéticas e confere concorrência, repetição e reconstrução. Para os testes Rust, use `cargo test`. O teste de reserva exige uma base descartável isolada em TEST_DATABASE_URL, sem outro worker, e `cargo test -- --include-ignored`.

[Conheça o fluxo de uma jogada e os testes previstos](docs/arquitetura.md)

## Arquitetura proposta

```mermaid
flowchart LR
    UI[React + TypeScript] -->|Traefik| API[Rust + Axum]
    API --> DB[(PostgreSQL + pgvector)]
    API --> CACHE[(Valkey)]
    W[Worker Rust] <--> DB
    W --> AI[Mestre e agentes opcionais]
    W --> R[Motor de regras]
```

| Desafio | Decisão de projeto |
| --- | --- |
| Preservar a autonomia do jogador | Pausar a cena quando uma decisão humana estiver pendente |
| Manter segredos entre personagens | Filtrar os fatos autorizados antes da busca por similaridade |
| Evitar efeitos duplicados | Identificar cada ação e conferir a versão da campanha antes de gravar |
| Testar sem pagar por chamadas de IA | Executar a mesa em Docker Compose com respostas simuladas |

## Roadmap

- [x] Definir a arquitetura local e o papel dos agentes.
- [x] Criar uma campanha e concluir a transferência determinística da chave.
- [x] Retomar a mesa após uma interrupção sem repetir efeitos.
- [x] Criar e retomar campanhas locais em uma biblioteca separada da demonstração.
- [x] Testar modelos configuráveis e acompanhar consumo na biblioteca.
- [x] Integrar o Mestre à campanha com exploração, diálogos e testes.
- [x] Validar a memória individual de cada personagem.
- [ ] Publicar uma demonstração jogável com uma aventura curta.

O MVP será desenvolvido localmente. A avaliação de hospedagem na AWS fica para depois da validação da mesa.

## Preparar a aventura

Em uma campanha própria, crie a ficha e abra **Mesa → Preparar aventura**. Confira o destino e confirme o lote. Abrir a mesa ou a biblioteca não chama o modelo. A demonstração da chave permanece independente.

- Com `AI_MODE=mock`, a simulação usa exemplos locais e fica separada da aventura definitiva.
- Com um provedor configurado, o Mestre usa `GM_MODEL` e até cinco chamadas por lote. A sexta etapa valida e sela o conjunto no PostgreSQL. O histórico público recebe apenas o selo.
- `DOSSIE_MAX_TOKENS=2048` limita a saída de cada chamada. `DOSSIE_DAILY_LIMIT=10` limita as tentativas reais por instalação e dia UTC, incluindo falhas. O painel de diagnóstico tem cota independente. O prazo inicial por chamada é `AI_TIMEOUT_SECONDS`. Cada tentativa pode gerar cobrança.
- Para gerar em partes, use `DOSSIE_GENERATION_MODE=incremental`, `DOSSIE_AUTO_CONTINUE=true` e `DOSSIE_MAX_RETRIES=5`. O modo adulto prevê 13 chamadas antes da validação final local. O infantil usa cinco escolhas de conteúdo pré-aprovado. Com a cota padrão de 10, o modo adulto precisa de mais de um dia. Ajuste a cota conforme seu orçamento.
- O PostgreSQL guarda cada parte validada. Se o provedor sinalizar corte, o servidor divide o pedido adulto quando houver vários campos. Falhas temporárias e respostas inválidas geram novas tentativas após 2, 4, 8, 16 e 32 segundos (cinco vezes mais em caso de HTTP 429). O contador zera após sucesso ou retomada manual. Ao esgotar as tentativas ou pausar, use **Retomar**. A chamada em curso ao pausar pode ser cobrada e sua resposta será descartada.
- Por padrão, `classic` usa uma chamada por etapa de conteúdo, com avanço automático e zero repetições. Use `DOSSIE_AUTO_CONTINUE=false` para autorizar uma chamada real por vez. O limite de saída por chamada continua sujeito ao modelo.
- A preparação continua ao fechar a página. Após reiniciar o servidor, volte à mesa e confirme a retomada. Mudar o destino ou as entradas narrativas requer descarte confirmado do rascunho. Use uma instância do servidor neste MVP local.
- O formato adulto usa três marcos, três missões e duas pistas por missão. No infantil, o modelo escolhe entre alternativas de um catálogo pequeno. Premissas muito específicas podem não se encaixar. Recomenda-se revisão por um adulto.
- **Escudo do Mestre** contém spoilers. Após confirmar, o titular pode consultar o conjunto e editar marcos, missões e pistas em JSON. Os índices começam em zero. Preserve as referências e use 5, 10 ou 15 de ouro. As revisões ficam no banco. Pessoas que compartilham a sessão local têm o mesmo acesso.

Para testar em ambiente descartável com o app em mock, execute `python3 -B tests/dossier.py`. Os testes com provedor HTTP simulado usam apenas loopback e schemas temporários em PostgreSQL via `TEST_DATABASE_URL` e `cargo test --locked -- --include-ignored`.

## Jogar a primeira cena

Em **Mesa**, escolha **Iniciar aventura** e confira o modelo. A partida fixa a revisão do dossiê ao começar. Recarregar recupera o turno e pede novo aceite antes de enviar ações ao provedor. A simulação usa uma partida separada. Volte ao modo real para recuperar uma partida definitiva.

1. Selecione uma sugestão e clique em **OK**, ou escreva até 2.000 caracteres. Digitar substitui a sugestão.
2. Experimente **Conversar**, **Investigar os arredores** e **Atravessar correndo** em mock. O simulador reconhece um conjunto limitado de verbos em português. Use ações diretas. No modo real, o servidor também exige um verbo reconhecido para autorizar investigação ou deslocamento.
3. Confira as chances antes de rolar. É possível desistir até esse momento. Após rolar, revele o resultado mesmo que tenha recarregado a página. Se a narração falhar, retome ou mantenha o resultado já calculado. Custos e críticos têm consequências narrativas.
4. Consulte **Turnos anteriores** na mesa ou **Histórico** para os eventos da campanha real. A simulação permanece na própria mesa.

O Mestre usa `GM_MODEL` e recebe contexto público dos últimos seis turnos, dados narrativos, nome, papel, habilidades e sistema do protagonista. A narração pode ter incoerências. O motor controla local, personagens presentes, resultados e pistas únicas. Para condições de descoberta em texto livre, a investigação explícita e a confirmação são a aproximação adotada no MVP. No público infantil, o servidor usa falas de catálogo. Recomenda-se acompanhamento adulto.

Por padrão, `MESA_DAILY_LIMIT=50` limita tentativas reais por instalação e dia UTC. `MESA_MAX_TOKENS=2048` limita a saída de cada chamada. Cada tentativa de geração consome uma unidade da cota, inclusive quando falha. O teto por envio é `MESA_MAX_CHAMADAS_POR_TURNO=4` (1 a 4), independente do limite de tokens. Sem autorização explícita, cada envio permite no máximo uma geração. Em cenas de grupo elegíveis, vale o menor valor entre o teto, a autorização daquele envio e a cota restante. Diálogos dirigidos continuam individuais. Não há reenvio automático. Uma retomada pode ser cobrada novamente. O ambiente continua local, com uma instância da API e identidade experimental por sessão.

O Mestre com IA ajusta as metas de palavras à cena e ao estilo da campanha adulta. Cenas maiores podem levar mais tempo e custar mais. Um teto menor reduz as metas. A narração admite até 6000 caracteres em cenas desenvolvidas e 1500 nas breves. O contexto recente inclui até seis turnos e 9000 caracteres de narração, sem cortar o histórico salvo. Se a resposta vier truncada, o jogo pausa sem registrar o turno. Retome manualmente quando desejar.

Em ambiente descartável com `AI_MODE=mock`, rode `python3 -B tests/scene.py` para verificar a mesa. O teste Rust `scene_recovery` usa um servidor HTTP de loopback e o PostgreSQL descartável de `TEST_DATABASE_URL`.

## Conversa na mesa

Escolha **Mestre** para agir ou selecione um personagem no campo **Para**. A resposta aparece no mesmo chat. No computador, Enter envia e Shift+Enter quebra a linha. O menu **Sugestões** preenche uma ação para revisar antes do envio. O painel à direita reúne o diário, o inventário, os interlocutores e os caminhos. No celular, abra **Aventura** para consultar o painel.

Participantes cadastrados como **Companheiro** acompanham o protagonista nas viagens e usam o modelo de NPC quando recebem uma mensagem. Cada um tem memória própria. Jogadores locais não são interpretados automaticamente pela IA. Só o destinatário escolhido responde. Depois de conversar com alguém, selecione **Mestre** para voltar a agir. No simulador, as respostas são locais.

## Recuperar um personagem

Em partidas adultas, o Mestre pode apresentar automaticamente uma pessoa na abertura ou em uma observação simples. Na simulação, experimente “Observo a viajante de capa verde”. Se alguém presente ficou sem botão de conversa, siga estes passos.

1. Na narração do local atual, inclusive em **Turnos anteriores**, escolha **Recuperar personagem**. A opção só aparece em narrações identificáveis do Mestre com a mesa pronta, sem pendências. Falas, pistas, resultados e mensagens de sistema ficam de fora.
2. Selecione ou digite um trecho literal de 2 a 60 caracteres que identifique a pessoa. Confira a prévia e escolha **Adicionar à cena** ou **Cancelar**. A inclusão não chama a IA nem envia uma fala.
3. Use **Falar com** e escreva a mensagem. A pessoa permanece nesse local quando você sai e volta. Ela não recebe conversas anteriores à entrada.

O limite é de quatro personagens adicionais por local. Nomes equivalentes em caixa e espaçamento no mesmo lugar reutilizam a pessoa existente. Apelidos diferentes podem criar outra pessoa. As inclusões ficam na partida e somem ao reiniciá-la. O Caderno permanece intacto. Partidas infantis seguem o catálogo.

Se uma observação repetir uma das três últimas narrações elegíveis desde a última viagem, a mesa pausa a ação sem registrar a repetição. Escolha **Cancelar ação** para tentar outra ideia ou **Retomar narração** para pedir uma continuação. Cada retomada real pode consumir cota e gerar cobrança.

## Descobrir lugares e voltar

Na aventura infantil em simulação, comece no Farol e experimente este percurso.

1. Em **Agir**, escreva “Procuro uma padaria para trabalhar”. Abra **Lugares descobertos** para conferir o mapa. Em **Saídas daqui**, escolha **Ir para Padaria da Ponte**.
2. Escolha **Falar com Davi** e envie uma mensagem. Marta também está em cena, mas a fala fica na memória de Davi. Use **Agir** para voltar a explorar.
3. Investigue e confirme a busca. Abra **Diário e inventário** e aceite a missão da farinha. Volte ao Farol e investigue até encontrar o rastro de farinha. Outra pista pode aparecer primeiro.
4. Volte à padaria. Com as duas pistas, descreva a solução em **Sua intervenção**, escolha **Resolver missão** e confirme a resolução. Reabra o diário e clique em **Receber recompensa**.

O simulador também reconhece “Procuro uma biblioteca”. Para caminhos desconhecidos, experimente “Caminhar”. Só destinos conhecidos e ligados ao local atual têm botão de viagem. Consultar o mapa, viajar por esses botões e recarregar a página não geram chamadas ao modelo.

Cada ação de exploração pode revelar uma ligação de ida e volta, até dois moradores, uma facção, um antagonista e uma missão opcional com duas pistas. O Mestre faz a proposta na própria narração e o motor valida os vínculos. O modo infantil usa o catálogo. Os planos privados não aparecem no mapa nem avançam em segundo plano. As descobertas ficam na partida, sem alterar o Caderno. O sistema não simula comércio, contratação ou salário.

Em ambiente descartável com `AI_MODE=mock`, execute `python3 -B tests/world.py` para verificar o percurso, a memória e o pagamento único.

## Memória dos personagens

**Agir** envia uma intenção ao Mestre. **Falar com** escolhe o personagem que vai ouvir sua mensagem. Confira **Em cena** antes de enviar. O Mestre pode usar as ações e falas públicas da mesa para manter a continuidade. O pedido ao NPC inclui somente o perfil dele, local, mensagem dirigida a ele e até seis lembranças autorizadas. Mesmo quando o NPC herda o modelo do Mestre, a aplicação monta pedidos separados. O modelo pode inventar detalhes.

Para experimentar em mock, inicie uma aventura, fale com Lia sobre uma ametista e mencione Teo. Caminhe até a praça. No **Escudo do Mestre**, confirme os spoilers e abra **Memória dos personagens**. Filtre por ametista e alterne entre os dois personagens. Abra um trecho para ver o turno, a autoria, o local e como o personagem soube. Conte a história a Teo e confira a nova origem. O simulador usa respostas fixas. A verificação da memória se faz no painel.

Só falas concluídas e chegadas ou saídas observadas alimentam a memória dos NPCs. Citar alguém não torna essa pessoa testemunha. Nas partidas antigas, confirme a presença caso conheça o personagem ou continue a sós. Uma fala antiga identificável permanece com o autor. Sem testemunhas registradas, a aplicação não atribui a outros personagens o que o jogador escreveu.

A busca textual funciona no PostgreSQL sem configuração adicional. Para busca por significado, veja [configuração da IA](docs/ia.md#busca-por-significado). O banco guarda também os textos e vetores. A sessão local compartilhada e o acesso direto ao banco não oferecem isolamento entre pessoas no mesmo computador.

Para testar localmente em ambiente descartável, execute `python3 -B tests/memory.py` com a API em mock. O teste Rust `memory_privacy` usa HTTP de loopback. Com a extensão instalada no banco temporário, use `EXPECT_VECTOR=1 cargo test --locked memory_privacy -- --ignored` com `TEST_DATABASE_URL` definido para exigir a verificação vetorial.

## Diário, inventário e desfechos

Abra **Diário e inventário** durante a partida. A primeira pista de cada missão gera uma anotação do protagonista. Aceite ou recuse a oferta. Para resolver uma missão aceita, investigue os dois lugares, volte ao responsável e descreva a solução. Confira a narração antes de confirmar. Receber o ouro é uma decisão separada. Cada missão rende um crédito único. Na simulação o saldo pertence à prévia.

Use **Avançar objetivo** para intervir no arco principal. No simulador, escreva “arriscar” para pedir um teste. No modo real o Mestre propõe se a ação resolveu o objetivo. O motor verifica ordem, fase, evidência, presença, pistas e dados. A confirmação humana avalia se a narração de fato atende ao objetivo. A história pode ter incoerências. Nenhuma missão secundária é obrigatória.

Em campanhas adultas, contornar uma oportunidade ou deixar passar um dia avança a ameaça. Quando ela estiver prestes a se concretizar, escolha intervir ou aceitar a consequência. No infantil, pedir ajuda também conta como progresso. O epílogo encerra as decisões da partida. Receba recompensas pendentes antes de confirmar. O Escudo exibe os critérios e o histórico privado do relógio.

Em instalação de teste com o simulador, execute `python3 -B tests/progress.py`. O inventário desta entrega contém anotações com origem. Não há comércio ou transferência livre.

## Correção por campo no Caderno

Na geração incremental adulta, a Taverna confere cada campo de um objeto JSON legível. Se o modelo acertar o objetivo do marco e errar a condição, o PostgreSQL guarda o objetivo e o próximo pedido solicita só a condição. A resposta pode incluir campos extras, mas o servidor ignora tudo que não foi solicitado. Campos já salvos permanecem intactos. Uma resposta ilegível ou marcada como cortada continua sujeita à divisão do pedido e às tentativas configuradas.

- `DOSSIE_JSON_SCHEMA=true` é o padrão. Envia o formato dos campos pendentes em `response_format`. Se o provedor responder HTTP 400 ou 422 mencionando o formato estruturado, o servidor usa JSON comum nas próximas chamadas do Caderno até reiniciar. Para provedores incompatíveis, configure `DOSSIE_JSON_SCHEMA=false`.
- Cada correção e cada nova tentativa após recusa do esquema conta como chamada, sujeita ao limite diário e à cobrança do provedor. Com avanço automático desativado ou tentativas esgotadas, use **Retomar**.
- O pedido recomenda até 160 caracteres. O servidor aceita até 240 por texto. O log identifica etapa, caminho do campo e motivo da rejeição sem registrar o conteúdo. Exemplo de diagnóstico com um campo ausente é `dossie etapa=2 campo=/0/when motivo=ausente`.

### Quando a IA devolve campos incompatíveis

O Caderno mostra o motivo de cada rejeição sem revelar o texto gerado. Se nenhuma resposta de um grupo de campos for aproveitável, o servidor divide o grupo quando possível e tenta novamente dentro da cota. Se o lote pausar, escolha **Retomar** para manter a premissa e os demais campos já validados. Rascunhos anteriores a esta versão passam a exibir motivos detalhados a partir da próxima resposta inválida.

Um marco pode vir com as chaves literais `/1/goal` e `/1/when`, ou com os mesmos valores aninhados no índice correspondente. Nomes simples como `goal` e `when` só são aceitos quando todos os campos pedidos pertencem ao mesmo registro. Um índice divergente não substitui o registro pedido.

## Preparação em segundo plano

O Caderno continua trabalhando mesmo com o navegador fechado. Para o FreeLLMAPI, configure o arquivo local e recrie o serviço `app`.

```dotenv
AI_STREAMING=true
AI_TIMEOUT_SECONDS=600
AI_IDLE_TIMEOUT_SECONDS=180
DOSSIE_TOTAL_TIMEOUT_SECONDS=0
```

- O streaming é opcional e se aplica à preparação do Caderno. O primeiro conteúdo pode levar até 600 segundos. Depois, cada trecho de texto ou raciocínio renova a espera de 180 segundos. Sinais de conexão sem conteúdo não renovam o prazo. Se o serviço devolver JSON comum, a resposta inteira precisa chegar dentro do prazo inicial. Se recusar streaming, configure `AI_STREAMING=false`. Os dois prazos aceitam de 1 a 3600 segundos. O prazo inicial também afeta as demais chamadas de IA que usam `AI_TIMEOUT_SECONDS`.
- O limite total em segundos inclui as esperas e o tempo com o servidor desligado. Zero desativa o limite. **Retomar** inicia outro lote com as partes validadas. A interface exibe tempo e atividade sem mostrar texto da aventura.
- Use uma instância de `app` neste MVP. Com `DOSSIE_AUTO_CONTINUE=true`, ao iniciar o servidor recupera lotes ativos autorizados nesta versão com a mesma campanha, ficha, modelo e destino. Um lote pausado ou antigo exige confirmação. A chamada interrompida pode ser refeita e cobrada novamente. O conteúdo parcial de uma chamada não é salvo.
- Para diagnóstico, use `docker compose logs --tail=100 app`. As linhas iniciadas por `dossie` registram etapa, tentativa, duração e resultado sem texto da campanha. Os códigos `timeout`, `idle_timeout` e `upstream_timeout` distinguem o prazo inicial, a inatividade e o limite do provedor.

## Se a preparação parar

- `DOSSIE_DAILY_LIMIT=unlimited` remove a cota local de preparação. O padrão é 10. Zero bloqueia as chamadas. As cotas do provedor, dos diagnósticos, da narração e dos embeddings são independentes. Tentativas ainda podem gerar cobrança.
- Após atualizar o arquivo local e o código, execute `docker compose up -d --build app`. Recarregue a mesa e confirme a retomada. As etapas salvas continuam disponíveis com o mesmo destino e modelo.
- Com streaming desativado, após timeout local ou liberação de cota, a retomada manual usa até o dobro de `AI_TIMEOUT_SECONDS` por chamada. Uma resposta HTTP 502, 408 ou 504 do serviço de IA pode encerrar o pedido antes desse prazo. Confira a disponibilidade do modelo antes de insistir. Mudar de modelo requer confirmação para reiniciar o rascunho.
