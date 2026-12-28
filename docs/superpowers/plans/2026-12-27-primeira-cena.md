# PR 7 | Plano de implementação
1. Reproduzir em tests/scene.py a abertura sem rota, o duplo envio e a retomada. Usar a ficha e a prévia de tests/dossier.py em instalação mock.
2. Em src/ai/turn.rs, validar a proposta contra local, elenco e pistas e resolver os testes com dice::Plan. Cobrir conversa, investigação, movimento e custo.
3. Em schema.sql e src/ai/scene.rs, separar partidas por campanha e simulação, fixar o dossiê e persistir fases, versão, reservas e pedidos. GET e POST em /api/campaigns/{c}/scene. Ampliar replay, bloqueio e configuração. Exercitar JSON inválido e retomada em HTTP local com cargo test -- --include-ignored.
4. Em web/Scene.tsx integrar consentimento, sugestões, texto, estados e resultados com Dossier e Panels. Verificar teclado, recarga e largura de 390 e 1280 pixels.
5. Rodar regressões, Clippy, build, Compose e revisão independente antes de publicar o PR.
