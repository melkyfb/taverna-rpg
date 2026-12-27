# Plano PR #3 | Campanhas locais

[Escopo aprovado](../specs/2026-12-27-campanhas-design.md). Usar a sessão existente e separar demonstrações sem descartar dados.

1. Gravar fixtures com o binário anterior. Em tests/campaigns.py verificar falha na listagem e criação antes de estender schema.sql, src/main.rs e src/campaigns.rs. Testar repetição concorrente por titular.
2. Cobrir rejeição da porta, sistema incompatível e cadastro durante teste. Em src/commands.rs implementar participantes e validação. Comparar leitura com replay e repetir tests/rolls.py.
3. Testar navegação real no Chromium. Implementar biblioteca e revisão do formulário em web/Library.tsx, adaptar web/main.tsx e web/Panels.tsx. Verificar recarga, duas abas e campos alterados.
4. Conferir migração repetida, dados pendentes, autorização, limites e apresentação móvel. Rodar build, testes, Clippy e Compose config. Documentar, revisar e publicar para aprovação.
