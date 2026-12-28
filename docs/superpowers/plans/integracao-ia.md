# Plano PR #4 | Diagnóstico de IA

[Contrato aprovado](../specs/2026-12-27-integracao-ia-design.md). Manter a biblioteca independente da configuração. Sem chamadas a serviços pagos nos testes.

1. Criar tests/ai.py para verificar GET /api/ai, POST /api/ai/tests e GET /api/ai/tests/{id}. Executar contra a versão anterior e confirmar a ausência do painel.
2. Em src/ai/provider.rs, validar configuração, implementar adaptadores mock e HTTP. Provar ausência de fallback, limite de resposta e seleção por função com um servidor Axum descartável.
3. Em schema.sql e src/ai.rs, registrar tentativas e reservar cota em transação curta. Testar com PostgreSQL descartável, dois titulares, mesma chave, uma vaga, reinício e versão obsoleta.
4. Criar painel React em web/Ai.tsx, integrar à biblioteca e conferir em celular e desktop. Exigir confirmação explícita com modelo e função em remoto.
5. Documentar .env e o perfil opcional Ollama. Verificar Compose, Clippy, builds, testes de regressão e isolamento de credenciais antes de abrir o PR.
