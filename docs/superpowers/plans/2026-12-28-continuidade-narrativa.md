# Continuidade narrativa e personagens em cena — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Dar voz a personagens presentes e interromper narrações repetidas sem perder ações.

**Architecture:** O servidor valida as aparições e altera apenas a cópia da partida. O comando manual passa pela transação já usada pela mesa. A interface oferece recuperação por trecho e explica a pausa.

**Tech Stack:** Rust, Axum, serde_json, SQLx, PostgreSQL, React, TypeScript e Playwright.

**Spec:** [Desenho aprovado](../specs/2026-12-28-continuidade-narrativa-design.md)

## Global Constraints

- Uma aparição por resposta, identificação literal de 2 a 60 caracteres, até quatro adicionais por local.
- Apenas partidas adultas para inclusão livre. Nunca reescrever turnos ou o Caderno.
- Sem IA na recuperação manual ou repetição automática de chamadas. Dados fictícios nos testes.
- Comparar até três narrações elegíveis desde a última viagem. Jaccard de trincas de palavras a partir de 20 palavras, limiar 0,85.
- Interface em 390 e 1280 px. Sem novas dependências de produção.

## Review Focus

1. Nome com espaços duplicados e caixa diferente não deve criar outro ID.
2. Personagem recuperado não ouve falas anteriores.
3. Duas abas não podem cadastrar duas vezes nem usar turno de outra cena.
4. Pista, rolagem e viagem não podem ser anuladas por semelhança textual.
5. Seleção no celular mantém acentos, permite cancelar e não envia diálogo.

---

### Task 1: Entrada automática e privacidade

Arquivos — criar `src/ai/continuity.rs`, registrar em `src/ai.rs`, alterar `src/ai/turn.rs` e `src/ai/memory.rs`. Testes no módulo novo.

- [ ] Escrever testes com uma aparição na abertura e outra em local sem residentes. Conferir que as testemunhas anteriores não mudam, a pessoa aparece em `after` e `memory::heard` é falso para uma fala anterior. Cobrir nomes equivalentes, colisão em outro local, quinto adicional, trecho ausente, segredos, criança e proposta antiga.
- [ ] Executar `cargo test --locked --bin taverna continuity` e verificar falha sem cadastro.
- [ ] Implementar `continuity::introduce(g: &mut Value, source: &str, label: &str) -> Result<usize, &'static str>`. Acrescentar ID estável ao final de cast, registrar marcador de origem e usar o trecho como perfil. Validar sem mutações parciais. Preservar testemunhas antes da entrada e atualizar presença ao finalizar.
- [ ] Aceitar `appearance` opcional na proposta JSON com uma identificação textual. Validar depois das ações explícitas, apenas em abertura ou observação sem efeitos. Marcar turnos novos com origem e tipo para uso posterior. Atualizar prompt e simulação adulta com ação fictícia “Observo a viajante de capa verde”. Não registrar proposta inválida.
- [ ] Repetir testes e conferir também `cargo test --locked --bin taverna ai::world`. Commit “Registra aparições validadas sem atribuir memórias passadas”.

### Task 2: Recuperação manual transacional

Arquivos — `src/ai/continuity.rs`, `src/ai/scene.rs`, `src/ai/turn.rs`, criar `tests/continuity.py`.

- [ ] Testar trecho de turno antigo sem marcador, fala de NPC, turno de sistema, pista, mudança de local, índice inválido, controle de titularidade, versão antiga, duas abas e reenvio do mesmo ID. Verificar que número de chamadas não cresce.
- [ ] Executar `python3 tests/continuity.py` em instalação mock descartável e observar rejeição da nova ação. Usar campanha adulta própria.
- [ ] Implementar `continuity::recover(g: &mut Value, index: usize, label: &str) -> Result<(), S>` consumindo `introduce`. Usar POST de cena com `kind="introduce"`, `target` como índice de turno desde zero e `text` como trecho. Não atribuir esse índice ao alvo de conversa. Exigir estado pronto, sem pendências ou final, validar o texto armazenado e o local. Reutilizar bloqueios e deduplicação de `send`. Retornar sem disparar narração, publicar uma entrada de sistema apenas para criação nova.
- [ ] Expor `recoverable: boolean` por turno na resposta pública usando o mesmo predicado do servidor. Para legado admitir narração sem falante, rolagem, pista ou sinal de sistema, com local confirmado. Não expor o elenco oculto.
- [ ] Repetir teste com diálogo, ida e volta, recarga e reset. Conferir isolamento e revisão do Caderno preservada. Commit “Recupera personagens de narrações públicas da cena”.

### Task 3: Interromper repetição sem perder progresso

Arquivos — `src/ai/continuity.rs`, `src/ai/turn.rs`, `src/ai/scene.rs`, `src/ai/tests.rs`.

- [ ] Testar igualdade com pontuação diferente, textos longos próximos e distintos, limite de três, viagem de volta, fala, risco, pista, aparição nova e comandos de deslocamento. Provar que a pausa conserva ação, sequência de turnos e memórias.
- [ ] Executar `cargo test --locked --bin taverna repetition` e reproduzir turno duplicado.
- [ ] Implementar `continuity::repeated(g: &Value, text: &str) -> bool` com normalização Unicode de caixa, pontuação como espaços e conjuntos de janelas de três palavras. Para textos curtos só igualdade. Excluir mensagens mecânicas e parar na última viagem.
- [ ] Em `turn::accept`, antes de aplicar observação sem efeito, retornar erro `repeated`. Usar pausa existente em `resolve`. Incluir instrução de continuidade em `prompt` na retomada. Provar com servidor HTTP falso que não há retry espontâneo e que cancelar não altera o mundo.
- [ ] Repetir testes com a regressão do PR #15. Commit “Pausa cenas repetidas e preserva a ação”.

### Task 4: Mesa e validação final

Arquivos — `web/Scene.tsx`, criar `web/RecoverPerson.tsx` e `web/recover-person.css`, atualizar `README.md`. Roteiro de navegador em pasta de trabalho.

- [ ] Reproduzir ausência do botão em navegador com partida adulta fictícia. Verificar que ações antigas indisponíveis não são oferecidas.
- [ ] Implementar componente com propriedades `text: string`, `busy: boolean` e `onConfirm: (label: string) => void`. Mostrar texto somente leitura, seleção ou digitação literal, prévia, cancelar e adicionar. Usar índice original em turnos anteriores e atual. Exibir “Falar com …” após confirmação, sem enviar fala. Mostrar aviso de repetição com retomar e cancelar, informando possível consumo.
- [ ] Verificar em 390 e 1280 px seleção com acentos, cancelamento, confirmação, atualização em outra aba, recarga, diálogo e retorno. Documentar limites e como recuperar personagens.
- [ ] Executar `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked -- --include-ignored` com banco descartável, `npm run build` em web e testes mock de continuidade, memória, mundo, progresso e gerenciamento. Commit “Permite recuperar personagens e retomar cenas na mesa”. Revisar diff e abrir PR sem integrar.
