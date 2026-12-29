# Ritmo narrativo adaptativo — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Adaptar o tamanho da narração à cena e à preferência de cada campanha.

**Architecture:** A configuração se reconstrói pelos eventos existentes. Uma política Rust seleciona o ritmo e limita a resposta antes da chamada. O React apresenta a preferência e uma ação opcional após viagens.

**Tech Stack:** Rust, Axum, PostgreSQL, React, TypeScript, Vite e testes Python.

**Spec:** [Desenho aprovado](../specs/2026-12-29-ritmo-narrativo-design.md)

## Global Constraints

- Partir do PR 19. Preservar histórico, ficha, Caderno, privacidade, efeitos do motor e retomada manual.
- Imersivo por padrão. Apenas Mestre adulto com IA. Preservar catálogo infantil, simulação e conversas rápidas.
- Preservar o .env local com MESA_MAX_TOKENS=4096. Novas instalações usam 2048. Não fazer chamadas reais nos testes.
- Rodar testes de API com servidor e banco pgvector descartáveis, conforme o fluxo de CI.

## Review Focus

1. Campanha antiga sem estilo abre sem alterar o replay.
2. Duas abas concorrentes não sobrescrevem a preferência durante geração.
3. Texto acentuado no limite é contado em caracteres.
4. Resposta truncada não entra no histórico nem gera outra chamada.
5. Viagem cancelada ou falha não oferece descrição do destino.

### Task 1: Preferência persistente

**Files:** src/campaigns.rs, src/commands.rs, src/main.rs, src/ai/scene.rs, tests/campaigns.py e tests/manage.py.

**Interfaces:** Config.narrativeStyle opcional com valores immersive, balanced e concise. Comando de campanha narrative_style com campo style, evento narrative_style com o mesmo campo. Usar campaigns::project para gravação e leitura.

- [ ] Em tests/campaigns.py verificar ausência para legado, valor explícito após recarga, rejeição de valor desconhecido, titular incorreto, versão antiga e partida ocupada. Em tests/manage.py conferir estilo após reset.
- [ ] Executar python3 tests/campaigns.py e verificar falha na criação com estilo.
- [ ] Validar o enum em Rust, omitir campo ausente na serialização e resolver ausência como immersive no uso. Aplicar o evento nos dois caminhos de projeção, sem alterar eventos antigos. Sob o bloqueio de campanha, aceitar mudança apenas sem partida ou em idle/ready sem geração ou resolução pendente. Preservar idempotência.
- [ ] Reconstruir servidor e executar python3 tests/campaigns.py e python3 tests/manage.py com sucesso.
- [ ] Commit das alterações deste passo com mensagem “Persiste estilo por campanha e preserva replay”.

### Task 2: Ritmo e orçamento

**Files:** criar src/ai/pace.rs, registrar em src/ai.rs. Alterar src/ai/{scene,turn,provider,tests}.rs, compose.yaml, .env.example e README.md.

**Interfaces:** pace::select(g: &Value, config: &Value, cap: u64) -> Pace com campos words: (usize,usize), tokens: u64 e chars: usize. Provider::narrate(&self, prompt: &str, talk: bool, cap: u64) -> Outcome. Preservar wrappers dos testes existentes.

- [ ] Criar testes pace_matrix e pace_limits. Conferir as oito faixas da tabela do desenho, fatores 1, 2/3 e 1/3 exceto troca rápida, teto 4096 e teto pequeno 512. Testar 6000 e 6001 caracteres “á”, 1500 e 1501 em troca rápida. Simular finish_reason length e exigir uma chamada e zero turnos salvos.
- [ ] Rodar cargo test --locked pace e confirmar falha pela política ausente.
- [ ] Selecionar por destinatário, abertura, efeito confirmado, visita anterior, investigação, rotina e ação simples, nessa ordem. Para ambiente novo incluir alternativa de cidade no prompt e reservar a maior faixa. Escalar metas pelo orçamento disponível. Usar min(cap, 256 + 4 × máximo de palavras), mantendo teto do provedor. Aplicar 6000 caracteres para cenas desenvolvidas e 1500 nas breves. Não impor mínimos. Manter modo infantil e simulado.
- [ ] Passar a mesma política ao prompt, provedor e validação. Incluir instruções do desenho em abertura, descoberta e resolução sem mudar os contratos JSON. Conservar seis turnos com até 9000 caracteres de narração no total, priorizando os mais recentes, mantendo ações e efeitos e sem truncar o registro persistido. Verificar que contexto e memória não duplicam nem revelam dados privados.
- [ ] Atualizar padrão em Rust, Compose, exemplo e documentação. Explicar custo, tempo, limites e retomada, sem alterar o arquivo local.
- [ ] Rodar cargo test --locked pace e cargo test --locked --bin taverna, exigindo sucesso dos testes habilitados.
- [ ] Commit “Adapta extensão da cena ao estilo e orçamento”.

### Task 3: Chegada opcional

**Files:** src/ai/{scene,turn,pace,tests}.rs e tests/scene.py.

**Interfaces:** campo público canDescribe booleano e comando de cena describe no envelope Cmd. Usar pace::select da tarefa 2.

- [ ] Criar teste describe_arrival com primeira chegada, retorno, cancelamento, falha, resultado narrado e duplo envio. Conferir posição, ouro, pistas e relógio idênticos antes e depois da descrição.
- [ ] Executar cargo test --locked describe_arrival e confirmar ausência da ação.
- [ ] Derivar elegibilidade do último movimento confirmado sem narração de chegada em ready. Calcular visitas anteriores excluindo o próprio movimento. Validar no servidor, usar a mesma confirmação de consumo da mesa e uma única geração. Aceitar apenas observação sem risco, aparição ou expansão. Preservar retomada manual e encerrar a oferta após o próximo turno.
- [ ] Executar cargo test --locked describe_arrival e python3 tests/scene.py com servidor atualizado. Exigir sucesso e nenhuma chamada extra ao confirmar a viagem.
- [ ] Commit “Oferece descrição opcional no destino”.

### Task 4: Controles e leitura

**Files:** web/Library.tsx, web/main.tsx, web/Scene.tsx, web/scene.css, web/api.ts e novo web/NarrativeStyle.tsx.

**Interfaces:** NarrativeStyle com props value, disabled e onChange para os três valores da tarefa 1. Consumir canDescribe e send("describe").

- [ ] Confirmar em campanha fictícia que faltam o seletor de criação e os ajustes na mesa. Registrar como teste manual de regressão.
- [ ] Adicionar “Estilo de narração” junto a Tom e fora da conversa nos ajustes. Exemplificar os estilos com versões de uma mesma cena. Explicar disponibilidade, desabilitar enquanto ocupado e indicar sucesso ou erro sem perder a seleção salva.
- [ ] Exibir “Descrever o local” apenas quando permitido, indicando uso de IA. Preservar quebras de parágrafo e rolagem do chat sem esconder o campo de envio.
- [ ] Executar npm run build em web e conferir a 375 e 1280 px com dados fictícios locais. Verificar troca, recarga, erro, abertura longa, retorno curto, pergunta breve e botão opcional.
- [ ] Rodar cargo fmt --check, cargo clippy --locked --all-targets -- -D warnings, cargo test --locked -- --include-ignored e todas as suítes tests/*.py no ambiente descartável. Exigir sucesso e git diff --check limpo.
- [ ] Commit “Permite escolher ritmo na criação e na mesa”. Revisar a branch e abrir PR sem integrar.
