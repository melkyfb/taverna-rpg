"""Conecta o app da Taverna ao container que publica a API de IA neste host."""
import argparse
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
NETWORK = "taverna-ia"
ALIAS = "taverna-ia.invalid"
LABEL = "taverna.ai.bridge"
DEST = ROOT / "compose.override.yaml"
PREFIX = []


def docker(*args, capture=True):
    result = subprocess.run([*PREFIX, "docker", *args], cwd=ROOT, text=True,
                            stdout=subprocess.PIPE if capture else None, check=True)
    return (result.stdout or "").strip()


def resolve(containers, port):
    matches = set()
    for cid, ports in containers.items():
        for key, bindings in (ports or {}).items():
            number, protocol = key.split("/")
            if protocol != "tcp":
                continue
            for b in bindings or []:
                if b["HostIp"] in ("127.0.0.1", "0.0.0.0") and int(b["HostPort"]) == port:
                    matches.add((cid, int(number)))
    if len(matches) != 1:
        raise SystemExit(f"Não há um único container com publicação TCP em 127.0.0.1:{port}. "
                         "Confira docker ps e o contexto Docker. Nenhuma alteração feita.")
    return matches.pop()


def override(port, host_port=None):
    return f"""# Gerado por scripts/conectar_ia.py
services:
  app:
    environment:
      AI_DOCKER_HOST_PORT: "{host_port or port}"
      AI_DOCKER_ENDPOINT: http://{ALIAS}:{port}/v1
    networks:
      - external_ai
networks:
  external_ai:
    external: true
    name: {NETWORK}
"""


def check_file(dest, port, host_port=None):
    if dest.is_symlink() or (dest.exists() and dest.read_text() != override(port, host_port)):
        raise SystemExit(f"Arquivo existente preservado: {dest}. Revise antes de continuar.")


def save(dest, port, host_port=None):
    check_file(dest, port, host_port)
    if not dest.exists():
        with dest.open("x") as f:
            f.write(override(port, host_port))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("container", help="Nome do servidor de IA já em execução")
    parser.add_argument("porta", type=int, nargs="?", default=3001)
    args = parser.parse_args()
    if not 1 <= args.porta <= 65535:
        parser.error("Porta inválida")
    if os.geteuid() != 0 and subprocess.run(
        ["docker", "info"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
    ).returncode:
        PREFIX.append("sudo")
    # Only inspect the selected provider's network bindings, never its environment.
    metadata = docker("container", "inspect", "--format",
                      "{{.Id}} {{.Name}} {{json .NetworkSettings.Ports}}", "--", args.container)
    actual, name, bindings = metadata.split(" ", 2)
    if name.lstrip("/") != args.container:
        raise SystemExit("Informe o nome completo do container do provedor.")
    cid, port = resolve({actual: json.loads(bindings)}, args.porta)
    check_file(DEST, port, args.porta)
    if (ROOT / "compose.override.yml").exists() or os.getenv("COMPOSE_FILE"):
        raise SystemExit("Há outra configuração Compose ativa. Confira os arquivos antes de continuar.")
    name = args.container
    print(f"Servidor de IA: {name} · porta do host {args.porta} → porta interna {port}", flush=True)
    current = docker("compose", "ps", "-q", "app")
    if current:
        current = docker("inspect", "--format", "{{.Id}}", current)
    if cid == current:
        raise SystemExit("A porta aponta para a própria Taverna.")
    if NETWORK not in docker("network", "ls", "--format", "{{.Name}}").splitlines():
        docker("network", "create", "--internal", "--label", LABEL + "=1", NETWORK)
    net = json.loads(docker("network", "inspect", NETWORK))[0]
    if (not net["Internal"] or (net.get("Labels") or {}).get(LABEL) != "1"
            or set(net.get("Containers") or {}) - {cid, current}):
        raise SystemExit("A rede taverna-ia não é exclusiva deste par. Nenhum serviço foi conectado.")
    if cid not in (net.get("Containers") or {}):
        docker("network", "connect", "--alias", ALIAS, NETWORK, cid)
    aliases = docker("inspect", "--format",
                     '{{json (index .NetworkSettings.Networks "taverna-ia").Aliases}}', cid)
    if ALIAS not in (json.loads(aliases) or []):
        raise SystemExit("O servidor está na rede sem o alias esperado.")
    save(DEST, port, args.porta)
    docker("compose", "config", "--quiet")
    docker("compose", "up", "--build", "-d", "app", capture=False)
    print("Abra a biblioteca → Inteligência artificial → Testar conexão. Nenhuma geração foi enviada.")


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as exc:
        raise SystemExit(f"O comando Docker falhou (código {exc.returncode}). Confira a mensagem acima.")
