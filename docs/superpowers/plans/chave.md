# Plano de implementação | A Chave da Taverna

[Contrato aprovado](../specs/2026-12-27-persistencia-design.md). Primeiro incremento local com Rust, Axum, SQLx e React. Sem chamadas de IA. A sessão local pertence a um único jogador.

- [x] Em tests/check.py, testar criar campanha, enviar ações e consultar resultado. Verificar falha sem API. Implementar criação e leitura em src/main.rs e schema.sql com estado inicial reconstruível.
- [x] Em src/lib.rs testar e implementar transferência pura por presença e custódia. Executar cargo test antes e depois.
- [x] Em tests/check.py verificar repetição, conflito de conteúdo, disputa de versão, fronteira entre campanhas e retomada. Implementar reserva, confirmação e reprodução do histórico. Executar testes contra PostgreSQL descartável.
- [x] Em web/ criar interface de uma sala com ação e histórico recuperável. Testar build, compor imagens e documentar início local. Validar arquivos e registrar em Git.

Revisar casos de perda de resposta, disputa, reserva vencida, acesso indevido e sequência incompleta. Snapshots, reversão, IA e rolagens ficam nos próximos incrementos.
