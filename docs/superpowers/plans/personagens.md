# Plano PR #2 | Personagens e dados

[Contrato aprovado](../specs/2026-12-27-personagens-e-dados-design.md). Manter mesa solo React, API Axum, Rust e PostgreSQL. Não enviar resultados secretos ao navegador. Preservar os eventos do PR #1.

1. Escrever testes em src/dice.rs para faixa, piso, empate e probabilidades. Confirmar falha com cargo test. Criar resolução pura e enumerar combinações. Testar limites antes de integrar.
2. Em tests/rolls.py testar POST /commands, prévia e leitura da campanha antiga. Observar falha na versão anterior. Estender schema.sql e src/main.rs. Em src/commands.rs serializar comandos por campanha, armazenar dados ocultos e revelar uma vez. Comparar replay com estado após recarga.
3. Testar em navegador a criação de ficha, o congelamento, a retomada e o histórico. Implementar abas em web/main.tsx e web/Panels.tsx. Conferir teclado, viewport estreita e build.
4. Rodar Clippy, testes de Rust e Python, validação Compose e revisão. Publicar a branch para revisão sem merge.

Foco de revisão: migração, edição concorrente, exposição de faces, ajustes duplicados e recarga entre preparação e revelação.
