# Preparação da aventura
1. Executar tests/dossier.py contra a API anterior e observar a falta da rota.
2. Implementar formato por etapa em src/ai/story.rs e separar geração de diagnóstico em provider.rs. Testar referências e público infantil.
3. Persistir reservas, cota, eventos e revisões em schema.sql e src/ai/dossier.rs. Testar falhas com HTTP local.
4. Integrar web/Dossier.tsx à mesa e ao histórico. Verificar teclado, largura móvel e desktop.
5. Rodar regressões, revisar o diff e publicar a branch para revisão.
