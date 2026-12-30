# Cenas em grupo — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Permitir que o Mestre coordene uma cena com até dois personagens, três intervenções adicionais e uma única publicação.

**Architecture:** O Rust valida o plano do Mestre e controla cada chamada. O PostgreSQL mantém o progresso provisório separado dos turnos publicados. A mesa e o replay usam o mesmo componente React.

**Tech Stack:** Rust, Axum, SQLx, PostgreSQL com pgvector, React, TypeScript e Vite.

**Spec:** [Desenho aprovado do PR 21](../specs/2026-12-29-cenas-em-grupo-design.md)

## Global Constraints

- Preservar PRs 19 e 20, o .env atual, o teto de 4096 tokens da instalação, o catálogo infantil, o simulador e o histórico legado.
- MESA_MAX_CHAMADAS_POR_TURNO de 1 a 4, padrão 4. Sem autorização explícita, no máximo uma geração por envio. Não repetir automaticamente nem iniciar chamadas reais nos testes.
- Apenas abertura e observação simples sem efeitos em campanha adulta com IA e presença confiável. Mensagens dirigidas continuam individuais. Nunca conceder efeitos pelas falas.
- Usar dados fictícios, provedor HTTP local programável e banco descartável. Executar cada tarefa em ordem, revisar antes de avançar e registrar um commit por tarefa.

## Review Focus

1. Reenvio de comando legado sem campo de consentimento não consome outra chamada.
2. Personagens homônimos, ausentes e recém-chegados não recebem memórias uns dos outros.
3. Pensamentos e segredos não chegam aos agentes. Uma primeira fala inválida não cria testemunhas.
4. Duas campanhas disputando a última vaga diária não excedem a cota.
5. Processo interrompido após a primeira fala não duplica o turno nem publica após reset.

---

### Task 1: Autorização e limites

**Arquivos** — src/ai/provider.rs, src/ai/scene.rs, .env.example, compose.yaml, README.md e tests/scene.py.

- [ ] Criar group_consent e group_config. Verificar `assert_eq!(effective(4, None), 1)`, autorização 2 com servidor 4, teto 1 com autorização 4, configuração ausente igual a 4 e rejeição de 0 e 5. Repetir o mesmo pedido antigo e verificar seq estável.
- [ ] Rodar `cargo test --locked group_` e confirmar falha por ausência da política.
- [ ] Adicionar `Config.group_cap: u8`, `Cmd.groupLimit: Option<u8>` no JSON com omissão quando ausente e `effective(cap: u8, approved: Option<u8>) -> u8` em scene.rs. Validar antes de reservar. Devolver groupCap, groupAvailable e cota restante em Game::public. Manter o limite efetivo em 1 em modos inelegíveis e para mensagens dirigidas. Guardar a permissão apenas para o pedido e revisão atuais.
- [ ] Verificar `cargo test --locked group_`, `python3 tests/scene.py` com servidor simulado e `docker compose config -q`. Documentar cobrança por tentativa e teto de gerações separado do limite de tokens.
- [ ] Commit “Limita gerações por envio com autorização explícita”.

### Task 2: Plano do Mestre e privacidade dos agentes

**Arquivos** — criar src/ai/group.rs, registrar em src/ai.rs e integrar src/ai/turn.rs, src/ai/memory.rs, src/ai/retrieval.rs e src/ai/tests.rs.

- [ ] Em group_plan e group_privacy, testar A, A–B, A–B–A, A–B–Mestre e rejeitar A–A, terceiro ID, ausente, recém-chegado e plano malformado. Usar marcadores privados distintos para dois homônimos. Conferir `assert!(!prompt.contains("SEGREDO_B"))` para A e ausência do pensamento do jogador, Caderno e histórico dirigido a B.
- [ ] Rodar `cargo test --locked group_` e observar falha dos testes novos.
- [ ] Definir `group::plan(before: &Value, accepted: &Value, raw: &Value, limit: u8) -> Option<Plan>`. Extrair campo opcional group antes da validação estrita da proposta. Validar primeiro a narração normal e só então o plano completo contra memory::present_all inicial. Descartar apenas o plano inválido. Cortar a sequência pelo orçamento após validar IDs, alternância e encerramento final opcional.
- [ ] Separar publicAction e publicScene como trechos literais das respectivas fontes. Exigir ao menos um trecho válido e verificar turn::safe. Excluir conteúdo interno ou ambíguo, inclusive em mensagens mistas. Não usar texto integral como fallback. Um trecho literal por si só não prova que foi dito em voz alta. Testar inclusive o Mestre sugerindo como público um pensamento literal.
- [ ] Criar `group::agent_prompt(person: &Value, recall: &Value, context: &PublicScene) -> String` com perfil próprio, recorte público e falas anteriores aceitas. Consultar memória por ID e local com busca textual sem novo embedding. Para encerramento usar somente contexto público. Validar resposta com campo text, 10–60 palavras como meta e máximo de 1500 caracteres. Recusar efeitos, troca de locutor e vazamentos.
- [ ] Rodar `cargo test --locked group_` e os testes de continuidade e ritmo. Exigir sucesso e ausência dos marcadores privados nas requisições capturadas.
- [ ] Commit “Valida quem fala e isola as lembranças de cada agente”.

### Task 3: Turno único e memória de testemunhas

**Arquivos** — src/ai/group.rs, src/ai/memory.rs, src/ai/turn.rs, src/ai/continuity.rs, src/ai/tests.rs e tests/memory.py.

- [ ] Criar group_witnesses e group_history. Assertar ausência de memória extra sem fala aceita, testemunha silenciosa ouvindo duas falas, ausente sem registros, autoria por ID, reindexação idempotente e histórico de seis turnos com `assert!(chars <= 9000)`.
- [ ] Rodar `cargo test --locked group_` e confirmar falha para o novo formato.
- [ ] Implementar `group::attach(turn: &mut Value, result: &GroupResult)`. Manter text original e anexar messages ordenadas com role, speakerId, nome registrado e text. Gravar generationCount e stopReason sem expor prompts nem plano privado. Registrar audiência inicial e trecho público da ação apenas quando uma fala de personagem for publicada.
- [ ] Em Game::index usar slots únicos por posição e audiência. Indexar apenas a ação pública e falas ouvidas para testemunhas, com autoria para o emissor. Preservar a ação completa para o Mestre e o comportamento de conversas individuais. Não duplicar entradas na recuperação. Incluir autoria no contexto recente e preservar a última observação do objeto. Recuperação de personagem limitada à narração inicial.
- [ ] Rodar `cargo test --locked group_` e `python3 tests/memory.py`. Confirmar igualdade entre cena salva e replay, incluindo turnos antigos sem messages.
- [ ] Commit “Registra falas públicas em um único turno com testemunhas”.

### Task 4: Geração sequencial e recuperação

**Arquivos** — src/ai/scene.rs, src/ai/group.rs, src/ai/provider.rs, src/ai/tests.rs, tests/scene.py e tests/manage.py.

- [ ] Usar servidor HTTP fictício em group_sequence e group_recovery. Conferir número e ordem exatos para limites de 1 a 4, diálogo dirigido, ausência de plano, fala inválida, timeout, truncamento, encerramento e cota concorrente. Em interrupção após A, exigir um evento com A, nenhuma chamada adicional e nenhuma mudança em ouro, relógio ou inventário.
- [ ] Rodar `cargo test --locked group_ -- --include-ignored` com TEST_DATABASE_URL descartável. Confirmar falha na segunda geração.
- [ ] Em resolve, validar o Mestre numa cópia privada do jogo. Usar geração sequencial com o modelo de cada papel e o ritmo do PR 20. Não chamar agentes se a resposta exige teste, confirmação, efeito, deslocamento, recuperação, descoberta ou introdução. Não gerar encerramento sem fala anterior válida.
- [ ] Separar token da reserva da cena dos tokens individuais de scene_usage. Antes de cada tentativa verificar token, seq, revisão, campanha e validade sob bloqueio curto. Reutilizar trava diária 67851292, renovar expiração pelo timeout mais dez segundos e contabilizar falhas e uso parcial. Não manter transação aberta durante HTTP.
- [ ] Guardar somente o resultado provisório aceito em campo privado do JSON de scenes e excluir esse campo da projeção pública e do índice. Em Game::load distinguir expiração comum de revisão substituída. Após expiração comum finalizar uma única vez os trechos válidos via Game::save. Descartar trabalho obsoleto após reset, exclusão ou troca de revisão. Sem resposta inicial válida, manter pausa manual. Depois de narração válida, concluir com motivo curto se faltar cota ou um agente falhar.
- [ ] Repetir os testes com duas leituras simultâneas após expiração, resposta tardia, reset e exclusão. Conferir `assert_eq!(published_events, 1)` na recuperação e zero eventos tardios após invalidação. Rodar `python3 tests/scene.py` e `python3 tests/manage.py`.
- [ ] Commit “Coordena as gerações com cota e publicação idempotente”.

### Task 5: Chat, consentimento e validação final

**Arquivos** — web/Scene.tsx, web/scene.css e web/Panels.tsx. Reutilizar SceneTurn no chat e no histórico.

- [ ] Com respostas locais fictícias, reproduzir a ausência da opção e a perda das intervenções no replay antigo.
- [ ] Oferecer “Permitir falas em grupo” desmarcado, mostrar teto efetivo e custo possível na autorização e nos ajustes. Vincular à campanha e revisão na memória da página. Desativar entre turnos, limpar ao recarregar e enviar groupLimit somente se autorizado. Manter o destinatário individual.
- [ ] Durante geração bloquear duplo envio, indicar andamento sem exibir dados provisórios e publicar cada bolha na ordem recebida. Mostrar a ação uma vez, o total real de gerações e motivo de parada parcial. Preservar parágrafos e rolagem em mensagens longas.
- [ ] Rodar `npm run build` em web. Conferir em 375 e 1280 px a sequência Você–Mestre–A–B–A, replay, limite 1, erro parcial, troca de campanha e autoria em turnos antigos.
- [ ] Rodar `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked -- --include-ignored` e todos os scripts tests/*.py no banco descartável com pgvector. Exigir sucesso e `git diff --check` limpo.
- [ ] Commit “Mostra as intervenções e o consumo da cena na mesa”. Revisar a branch completa e abrir o PR sem integrar.
