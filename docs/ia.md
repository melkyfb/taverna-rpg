# Testar os modelos da Taverna

Abra **Inteligência artificial** na biblioteca. O painel mostra os modelos que o servidor leu ao iniciar. **Atualizar** só consulta o banco local. **Testar conexão** procura o modelo escolhido na lista do provedor. Uma lista incompleta não impede a geração.

**Testar geração** envia apenas a instrução “Descreva uma taverna em uma única frase curta em português.” O limite solicitado é de 64 tokens de saída. Os testes não alteram fichas, rolagens ou campanhas. O painel exibe o texto da resposta uma vez. O banco guarda métricas e estado da tentativa.

## Começar sem credenciais

O modo padrão é `mock`. Quem já tem um arquivo `.env` com DB_PASSWORD pode mantê-lo. O simulador retorna sempre a mesma frase, sem rede externa. Para mudar de modo, edite o .env local na raiz do projeto, preserve DB_PASSWORD e recrie o serviço app. Os comandos abaixo pressupõem que o Compose já foi iniciado. Ao atualizar o código pela primeira vez, execute `docker compose up -d --build`.

## Ollama local

O perfil local mantém o Ollama numa rede interna, sem publicar portas, com o uso da nuvem desativado. É preciso preparar os pesos separadamente. Use um modelo local de texto já baixado para uma instalação de Ollama e compatível com o hardware disponível. Confira se o diretório de modelos contém as pastas manifests e blobs. Os comandos usam a pasta do usuário como exemplo. Ajuste o caminho se a instalação de origem usar outra pasta.

```sh
docker compose --profile local up -d ollama
docker compose --profile local cp "$HOME/.ollama/models/." ollama:/root/.ollama/models
docker compose --profile local restart ollama
docker compose --profile local exec ollama ollama list
```

Copie o identificador completo exibido na listagem para GM_MODEL. A imagem do Ollama pode precisar ser baixada pelo Docker. A cópia de pesos é local e pode consumir bastante espaço.

```dotenv
AI_MODE=local
AI_BASE_URL=http://ollama:11434/v1
GM_MODEL=identificador-local
AI_API_KEY=
```

Execute `docker compose --profile local up -d --force-recreate app` com o serviço ollama já ativo. Se parar a pilha inteira, use `docker compose --profile local up -d` para subir ambos. Confira o nome do modelo e o tempo de carregamento se a geração falhar. [Compatibilidade do Ollama](https://docs.ollama.com/api/openai-compatibility) e [execução local](https://docs.ollama.com/faq).

## Servidor de IA em outro Docker Compose

Para uma API compatível com Chat Completions no mesmo computador, use o nome completo do container e a porta TCP publicada em 127.0.0.1. O exemplo abaixo usa FreeLLMAPI. Confirme que a chave pertence a esse serviço e que GM_MODEL identifica um modelo disponível. Não use uma chave de outro provedor.

```dotenv
AI_MODE=local
AI_BASE_URL=http://127.0.0.1:3001/v1
AI_API_KEY=
GM_MODEL=
```

Preencha os valores no .env e, na pasta da Taverna, execute:

```sh
python3 scripts/conectar_ia.py freellmapi-freellmapi-1 3001
```

O script confere o mapeamento do container indicado, cria a rede interna taverna-ia e conecta o provedor com o alias taverna-ia.invalid. O arquivo local compose.override.yaml conecta app a essa rede e informa a porta interna. O servidor só troca o destino quando o modo é local e a URL de loopback corresponde à porta selecionada. A configuração original da aplicação e o arquivo .env são preservados. O tráfego usa HTTP dentro da rede compartilhada. Use somente serviços de confiança. O acesso à rede externa pelo próprio provedor continua possível.

Abra **Inteligência artificial** e confira o modo **Docker externo**. **Testar conexão** consulta a lista de modelos com autenticação quando há chave. A geração pede confirmação porque o servidor pode encaminhar pedidos pagos. Em caso de recriação do container do provedor, rode o script novamente para restaurar a associação de rede. O servidor de IA precisa escutar na interface de rede do container.

Para desfazer, mova somente o arquivo gerado, selecione mock no .env e recrie app. Depois desconecte o provedor e remova a rede dedicada se não houver outros usuários:

```sh
mv compose.override.yaml compose.override.yaml.disabled
docker compose up -d --force-recreate app
docker network disconnect taverna-ia freellmapi-freellmapi-1
docker network rm taverna-ia
```

## Provedor remoto

Use um provedor de confiança que aceite Chat Completions, autenticação Bearer e o parâmetro max_tokens. A URL base HTTPS deve incluir o prefixo da API, sem /models ou /chat/completions no fim. Os exemplos abaixo são fictícios. Preencha a chave somente no .env local. Não publique arquivos de ambiente ou a saída completa de docker compose config.

```dotenv
AI_MODE=remote
AI_BASE_URL=https://api.example.invalid/v1
AI_API_KEY=
GM_MODEL=identificador-do-provedor
```

Execute `docker compose up -d --force-recreate app`. Se estava usando o modo local, pode parar o Ollama com `docker compose --profile local stop ollama`. A geração remota exige confirmação no painel e pode gerar cobrança. O teste de conexão também envia uma requisição autenticada ao provedor. Para voltar ao modo simulado, altere AI_MODE para mock, remova os dados remotos e recrie app.

## Ajustes e interpretação

| Campo | Efeito |
| --- | --- |
| NPC_MODEL, SUMMARY_MODEL | Se vazios, usam GM_MODEL no mesmo provedor. |
| EMBEDDING_MODEL | Reservado para a busca semântica futura. |
| AI_TIMEOUT_SECONDS | Prazo de cada chamada, de 1 a 300 segundos. Padrão 120. |
| AI_MAX_RETRIES | De 0 a 3 repetições em falhas transitórias da listagem. Padrão 0. A geração nunca é reenviada automaticamente. |
| AI_DAILY_TEST_LIMIT | Dez gerações reais por dia por padrão, somando modos local e remoto e todas as sessões. Zero bloqueia ambas. |

A cota renova à meia-noite UTC. Toda geração real iniciada conta, inclusive falhas. É um limite de tentativas de diagnóstico, sem garantia de custo financeiro. Os totais de tokens dependem dos campos enviados pelo provedor. Um traço indica valor desconhecido. A latência inclui novas tentativas de listagem.

O painel mostra o uso da sessão atual e o saldo global. Após recriar app, atualize o painel antes de confirmar outro teste. Uma falha de configuração não desativa o restante da mesa. Use apenas em ambiente local confiável. A identidade experimental do navegador não serve de autenticação para implantação pública.
