# PR 8 | Memória individual
1. Reproduzir o erro de audiência com tests/memory.py sobre a cena mock. Separar fala e ação em src/ai/scene.rs e turn.rs. Registrar índices de presença nos turnos e testar destino errado.
2. Criar fontes em schema.sql e src/ai/memory.rs, com índice textual e reconstrução local. Verificar por POST /scene/memory a autoria, testemunhas e isolamento.
3. Adicionar embeddings opcionais em provider.rs e retrieval.rs com cota e pgvector. Inspecionar os pedidos via provedor HTTP isolado e testar busca textual sem extensão.
4. Integrar os controles em web/Scene.tsx e painel no Escudo. Verificar teclado, largura móvel, restauração de foco e consentimento.
5. Executar suíte Rust e Python, Clippy, build web, Compose e revisão independente antes de publicar.
