# Integração com um provedor Docker externo

A extensão aprovada permite compartilhar uma rede entre dois projetos no mesmo Docker. O endereço de loopback do host não deve ser usado dentro da aplicação. Manter o Ollama embutido e o modo simulado inalterados.

1. Em src/ai/provider.rs, testar a URL interna e a recusa de endereços arbitrários antes de implementar o adaptador. Exigir confirmação da geração quando o provedor é administrado fora da Taverna.
2. Testar em tests/network.py o mapeamento de porta externa para interna e a preservação dos arquivos locais. Em scripts/conectar_ia.py conectar somente o provedor identificado e app. Se o mapeamento for ambíguo ou ausente, interromper.
3. Verificar o Compose resultante com dados sintéticos, testar o contrato HTTP local e o painel. Nunca publicar .env, anexar o socket Docker ou efetuar geração real na validação.
4. Documentar como repetir e desfazer a configuração. Publicar em PR separado, sem merge.
