# PR #4 | Integração e diagnóstico de IA

Opção C escolhida. Proposta técnica para revisão. O jogador deve conseguir verificar o modelo que responderá pelo Mestre, testar a conexão e acompanhar o consumo sem alterar uma campanha.

## Decisão

Usar apenas chamadas HTTP espalhadas pela aplicação exigiria adaptar cada função ao trocar de protocolo. Criar um cliente nativo por fornecedor agora multiplicaria as integrações antes da primeira aventura. A opção C define uma interface Rust comum para consultar modelos e gerar texto, com adaptadores intercambiáveis. A primeira entrega terá um simulador determinístico e um cliente de Chat Completions compartilhado entre Ollama local e um endpoint remoto compatível. Um endpoint ativo por instalação. Modelos distintos por função são permitidos nesse endpoint.

## Configuração local

O Compose atual já executa o worker dentro de app. Restringir a configuração de IA ao lado servidor desse processo. A API expõe somente uma projeção pública do estado. Documentar no README como recriar app após mudanças no .env. Preservar DB_PASSWORD e volumes. Não instalar modelos nem habilitar provedores remotos automaticamente.

| Variável | Comportamento proposto |
| --- | --- |
| AI_MODE | mock por padrão, local ou remote mediante escolha explícita |
| AI_BASE_URL | Em local, somente http://ollama:11434/v1 na rede interna. Em remote, exigir URL HTTPS definida no servidor, sem credenciais embutidas, parâmetros ou fragmentos |
| AI_API_KEY | Obrigatória em remote. Ignorar nos demais modos. Nunca retornar, gravar no banco ou registrar em logs |
| GM_MODEL | Obrigatório para inferência real |
| NPC_MODEL e SUMMARY_MODEL | Quando vazios, herdam GM_MODEL. Mostrar a herança no painel |
| EMBEDDING_MODEL | Reservado para o RAG. Indicar que a função está inativa |
| AI_TIMEOUT_SECONDS | 120 por padrão, inteiro de 1 a 300 |
| AI_MAX_RETRIES | 0 por padrão. Até 3 repetições apenas na consulta de modelos em falhas transitórias |
| AI_DAILY_TEST_LIMIT | 10 tentativas reais de geração por instalação e dia UTC. Zero desliga geração real de teste |

Em modo local, oferecer serviço Ollama opcional com volume próprio de pesos, sem porta publicada. Executar inferência local sem acesso externo do serviço, com pesos instalados previamente. Documentar preparação separada dos pesos. Não mudar de modo após falha. Configuração inválida desativa apenas o adaptador e informa a variável problemática. A biblioteca, as fichas e os dados continuam acessíveis.

## Painel e limites

A biblioteca recebe o botão **Inteligência artificial**. Exibir modo, modelos, último diagnóstico e uso do dia. A tela é de leitura. Abrir, atualizar e navegar entre campanhas não consulta o provedor. Usar a identidade X-Session atual. A identidade local é experimental e não habilita exposição pública.

1. **Testar conexão** solicita ao servidor a listagem de modelos, sem gerar texto. Distinguir configuração ausente, autenticação rejeitada, provedor indisponível, listagem não suportada e modelo não encontrado na lista. Não bloquear o teste de geração só porque a lista é incompleta.
2. **Testar geração** permite escolher Mestre, NPC ou resumo. Mostrar modelo efetivo e, em remoto, aviso de possível cobrança e confirmação antes de enviar. Usar uma frase de teste fixa em português, sem ficha, campanha, histórico, segredo ou texto fornecido pelo navegador. Limitar a saída a 64 tokens. Exibir resposta curta como texto simples. O simulado deve estar identificado em cada resultado.
3. A interface nunca aceita do navegador chave, destino, modelo arbitrário ou prompt. Somente a função, o ID da tentativa e a confirmação remota. O cliente HTTP não segue redirecionamentos. Limitar tamanho da resposta e traduzir falhas sem reproduzir corpo bruto, cabeçalhos ou URL.
4. Registrar em PostgreSQL tipo de teste, função, modo, modelo, estado, instante, latência e tokens de entrada e saída informados. Não persistir textos. Mostrar contagem de tentativas, falhas e latência média separadas por operação e modo. Tokens ausentes são desconhecidos. Identificar totais parciais. Não converter tokens em dinheiro. Mostrar saldo de testes reais e data de renovação.
5. Reservar a vaga de geração real em transação curta antes da chamada, com unicidade do pedido e concorrência controlada. Falhas e timeouts contam. Reenvio do mesmo ID retorna estado e métricas, sem nova inferência. O texto só acompanha a resposta original. Conflito de parâmetros retorna 409. Ao esgotar, recusar com 429. Não manter transação aberta durante HTTP. Expirar tentativas interrompidas sem reenvio automático. O limite cobre apenas diagnósticos e não garante um teto financeiro da conta.

## Confirmação e privacidade entre sessões

O painel recebe um identificador opaco da configuração ativa, renovado a cada inicialização do serviço. Vincular a confirmação de geração ao identificador e à função exibida. Se a configuração mudou, retornar 409 antes de reservar cota e solicitar nova confirmação. Repetições já registradas nunca disparam chamadas.

Nesta instalação solo, as sessões locais compartilham o limite diário. Exibir apenas saldo global e métricas da própria sessão. Consultas de tentativas devem exigir a sessão de origem e devolver 404 para outra sessão. Testar mudança de configuração entre confirmação e envio e ausência de dados cruzados entre duas sessões.

## Verificação

- Um .env anterior com apenas DB_PASSWORD inicia em mock. Nenhuma requisição externa durante a navegação ou nos testes simulados.
- Servidor HTTP de teste local em ambiente isolado valida os contratos, seleção por função, ausência de dados da campanha e tratamento de erro, inclusive respostas sem contagem de tokens. Usar configuração exclusiva de testes sem flexibilizar o modo remoto de produção.
- Com uma vaga e duas requisições simultâneas, aceitar uma. Repetir após reinício e verificar persistência do consumo. Confirmar que apenas a consulta de modelos pode repetir.
- Inspecionar logs, resposta pública e bundle com chave sentinela. Testar painel por teclado, em celular e desktop, e repetir as suítes dos PRs anteriores.
- Validação com provedor real é opcional e depende de configuração explícita. Não executar testes pagos automaticamente.

## Fora deste incremento

Dossiê secreto, narrativa livre, mensagens de jogadores, execução de agentes, embeddings e preços por campanha entram nas próximas etapas. O implementador escolhe nomes internos, cliente HTTP, índices e apresentação visual.

[Referência de compatibilidade do Ollama](https://docs.ollama.com/api/openai-compatibility)
