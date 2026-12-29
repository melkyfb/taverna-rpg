import { Memory } from "./Memory";
import { Scene } from "./Scene";
import { useState, useEffect, useRef } from "react";
import { api } from "./api";
import "./dossier.css";
type Status = {
  state: string;
  child: boolean;
  mode: string;
  model: string;
  version: number;
  revision: string;
  batch?: string;
  action: string;
  done: number;
  issues?: Record<string, string> | null;
  piece: number;
  pieces: number;
  calls: number;
  retries: number;
  retry: number;
  wait: number;
  incremental: boolean;
  auto: boolean;
  remaining: number | null;
  cap: number;
  repair?: number;
  error?: string;
  failure?: string;
  streaming: boolean;
  idle: number;
  total: number;
  elapsed?: number;
  inactive?: number | null;
  timeout: number;
  usage: { tokens: number; partial: boolean };
};
type Secret = {
  audit?: unknown;
  batch: string;
  serial: number;
  parts: unknown[];
  child: boolean;
};
const problems: Record<string, string> = {
  ausente: "campo ausente ou com nome diferente",
  objeto_esperado: "a IA devolveu outro formato em vez do objeto solicitado",
  texto_longo: "texto com mais de 240 caracteres",
  vazio: "texto vazio",
  controle: "texto com caracteres de controle",
  tipo_invalido: "tipo de valor incorreto",
  ouro_invalido: "quantidade de ouro fora dos valores permitidos",
  duplicado: "valor repetido em outra parte",
};
const fieldNames: Record<string, string> = {
  goal: "Objetivo",
  when: "Condição",
  task: "Tarefa",
  hint: "Pista",
  gold: "Ouro",
  name: "Nome",
  conflict: "Conflito",
  motive: "Motivação",
  force: "Ameaça",
  without_help: "Consequência",
};
const reasons: Record<string, string> = {
  stopped: "Geração pausada. As partes validadas foram salvas.",
  manual: "Parte salva. Retome para gerar a próxima.",
  truncated: "A resposta atingiu o limite de saída. Confira DOSSIE_MAX_TOKENS.",
  split_timeout:
    "O prazo da chamada terminou. O pedido foi dividido em partes menores.",
  split_idle:
    "A IA parou de enviar conteúdo. O pedido foi dividido em partes menores.",
  split_upstream:
    "O provedor encerrou a espera. O pedido foi dividido em partes menores.",
  split: "Resposta interrompida. O pedido foi dividido em partes menores.",
  stream_error: "O serviço de IA informou uma falha durante a transmissão.",
  idle_timeout: "A IA parou de enviar conteúdo. Retome para tentar novamente.",
  total_timeout:
    "O tempo total deste lote terminou. Retome para continuar com as partes salvas.",
  quota_restored: "A geração está liberada novamente. Retome para continuar.",
  quota: "Cota diária esgotada. Retome após 00h UTC.",
  interrupted: "Preparação interrompida.",
  gateway:
    "O provedor retornou HTTP 502. Tente mais tarde ou confira a disponibilidade do modelo. Retomar pode gerar outra cobrança.",
  timeout: "A Taverna atingiu o limite de espera.",
  upstream_timeout:
    "O provedor encerrou a espera (HTTP 408 ou 504). Confira o serviço de IA antes de retomar.",
  partial: "Campos válidos salvos. Faltam apenas as correções desta parte.",
  schema_refused:
    "O provedor recusou o formato estruturado. A próxima tentativa usará JSON comum.",
  split_invalid:
    "A resposta não passou na validação. O pedido foi dividido em partes menores.",
  invalid: "A resposta da IA não passou na validação.",
  malformed: "Resposta incompleta ou fora do formato.",
  auth: "Verifique a credencial do provedor.",
  rate_limited: "O provedor limitou as chamadas.",
  missing: "Modelo indisponível.",
};
export function Dossier({
  config,
  id,
  version,
  refresh,
}: {
  id: string;
  version: number;
  config: import("./Library").Config;
  refresh: () => Promise<void>;
}) {
  const trigger = useRef<HTMLButtonElement>(null);
  const path = "/" + id + "/dossier";
  const [s, set] = useState<Status>();
  const [review, ask] = useState("");
  const [busy, lock] = useState(false);
  const [error, warn] = useState("");
  const [doc, show] = useState<Secret>();
  const [draft, edit] = useState("");
  const [retry, again] = useState(0);
  useEffect(() => {
    let alive = true;
    let timer: number;
    async function read() {
      try {
        const value: Status = await api(path);
        if (!alive) return;
        if (value.version !== version) {
          await refresh();
          return;
        }
        set(value);
        if (value.state === "running") timer = window.setTimeout(read, 850);
      } catch {
        if (alive) warn("Não foi possível consultar a preparação.");
      }
    }
    void read();
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [path, version, retry]);
  async function send(action: string) {
    if (!s) return;
    lock(true);
    warn("");
    try {
      if (action === "shield" || action === "save") {
        const b =
          action === "save"
            ? { serial: doc?.serial, changes: JSON.parse(draft) }
            : {};
        const value: Secret = await api(path + "/shield", {
          confirmed: true,
          batch: doc?.batch ?? s.batch,
          ...b,
        });
        show({ ...value, batch: s.batch! });
        edit(JSON.stringify(value.parts.slice(1, 4), null, 2));
      } else {
        set(
          await api(path, {
            confirmed: true,
            revision: s.revision,
            version,
            batch: s.batch,
            action: action === "stop" ? action : s.action,
            id: crypto.randomUUID(),
          }),
        );
        again((x) => x + 1);
      }
    } catch (e) {
      warn(
        String(e).includes("409")
          ? "Versão alterada ou ação pendente. Atualize antes de continuar."
          : action === "save"
            ? "Confira o JSON, os campos e as referências."
            : "Falha de comunicação. Atualize o estado antes de tentar novamente.",
      );
    } finally {
      lock(false);
      ask("");
    }
  }
  const mock = s?.mode === "mock";

  const button =
    s?.action === "restart"
      ? "Reiniciar rascunho"
      : s?.action === "repair"
        ? "Corrigir a partir da etapa " + ((s.repair ?? 0) + 1)
        : s?.action === "resume"
          ? "Retomar"
          : "Preparar aventura";
  return (
    <div className="dossier">
      {error && (
        <p role="alert">
          {error}{" "}
          <button
            onClick={() => {
              warn("");
              again((x) => x + 1);
            }}
          >
            Atualizar
          </button>
        </p>
      )}
      {s && (
        <>
          <small>Caderno do Mestre</small>
          {s.state === "ready" || s.state === "preview" ? (
            <>
              <h2>
                {s.state === "ready"
                  ? "Aventura preparada pelo Mestre"
                  : "Simulação concluída"}
              </h2>
              {s.state === "preview" && (
                <p>
                  Prévia de teste. A aventura definitiva continua disponível ao
                  configurar um modelo real.
                </p>
              )}
              {!doc && !review && (
                <Scene
                  config={config}
                  shield={
                    <button
                      className="reset"
                      ref={trigger}
                      onClick={() => ask("shield")}
                    >
                      Escudo do Mestre
                    </button>
                  }
                  id={id}
                  version={version}
                  refresh={refresh}
                  unavailable={!!s.error || (s.state === "ready" && mock)}
                />
              )}
              {doc ? (
                <div className="shield">
                  <button
                    disabled={busy}
                    onClick={() => {
                      show(undefined);
                      requestAnimationFrame(() => trigger.current?.focus());
                      edit("");
                      warn("");
                    }}
                  >
                    Fechar Escudo
                  </button>
                  <h3>Escudo do Mestre · revisão {doc.serial}</h3>
                  {doc.audit != null && (
                    <details>
                      <summary>Marcos e relógio da partida</summary>
                      <pre>{JSON.stringify(doc.audit, null, 2)}</pre>
                    </details>
                  )}
                  <Memory id={id} batch={doc.batch} />
                  <details>
                    <summary>Premissa e mundo</summary>
                    <pre>
                      {JSON.stringify([doc.parts[0], doc.parts[4]], null, 2)}
                    </pre>
                  </details>
                  <p>
                    Preserve a estrutura e os índices. Ouro permitido em cada
                    missão — 5, 10 ou 15.{" "}
                    {doc.child &&
                      "No modo infantil, altere apenas o ouro e a ordem das pistas."}
                  </p>
                  <label>
                    Marcos, missões e pistas (JSON)
                    <textarea
                      rows={15}
                      spellCheck={false}
                      autoComplete="off"
                      value={draft}
                      onChange={(e) => edit(e.target.value)}
                    />
                  </label>
                  <button disabled={busy} onClick={() => send("save")}>
                    Salvar revisão
                  </button>
                </div>
              ) : review === "shield" ? (
                <>
                  <p>Contém spoilers. Você verá os segredos desta aventura.</p>
                  <button disabled={busy} onClick={() => send("shield")}>
                    Revelar segredos
                  </button>
                  <button disabled={busy} onClick={() => ask("")}>
                    Voltar
                  </button>
                </>
              ) : null}
            </>
          ) : s.error ? (
            <p>Confira {s.error} na configuração de IA.</p>
          ) : (
            <>
              {s.state !== "idle" && (
                <div role="status">
                  <p>
                    Etapa {Math.min(6, s.done + 1)} de 6 ·{" "}
                    {s.state === "running" && s.wait > 0
                      ? `${s.failure === "partial" ? "Campos válidos salvos. " : s.failure === "schema_refused" ? "Tentando sem o esquema. " : ""}Nova tentativa ${s.retry} de ${s.retries} em ${s.wait} s.`
                      : s.failure
                        ? reasons[s.failure] || "Falha no provedor."
                        : "Preparando a aventura…"}
                  </p>
                  {s.issues &&
                    ["partial", "invalid", "split_invalid"].includes(
                      s.failure ?? "",
                    ) && (
                      <ul>
                        {Object.entries(s.issues).map(([path, reason]) => (
                          <li key={path}>
                            {fieldNames[path.split("/").pop() ?? ""] ??
                              "Campo solicitado"}{" "}
                            · {problems[reason] ?? "valor inválido"}
                          </li>
                        ))}
                      </ul>
                    )}
                  {s.action === "resume" &&
                    ["partial", "invalid", "split_invalid"].includes(
                      s.failure ?? "",
                    ) && (
                      <p>
                        Retomar mantém o que já foi validado e pede os campos
                        pendentes.
                      </p>
                    )}
                  {s.failure === "timeout" && s.action === "resume" && (
                    <p>
                      Ao retomar, a Taverna aguardará até {s.timeout} s{" "}
                      {s.streaming
                        ? "pelo primeiro trecho de cada chamada"
                        : "por chamada"}
                      . As partes válidas serão mantidas. Se persistir, confira
                      o modelo no painel de IA. Trocar de modelo exige reiniciar
                      o rascunho.
                    </p>
                  )}
                  {s.incremental && s.pieces > 0 && (
                    <p>
                      Partes salvas nesta etapa · {s.piece} de {s.pieces}
                    </p>
                  )}
                  <progress
                    value={s.done + (s.pieces ? s.piece / s.pieces : 0)}
                    max="6"
                  />
                  {s.state === "running" && !mock && (
                    <>
                      <p>
                        Tempo do lote · {Math.floor((s.elapsed ?? 0) / 60)} min{" "}
                        {(s.elapsed ?? 0) % 60} s
                      </p>
                      {s.streaming && !s.wait && s.done < 5 && (
                        <p>
                          {s.inactive == null
                            ? "Aguardando o primeiro trecho da IA…"
                            : s.inactive < 4
                              ? "Recebendo conteúdo da IA…"
                              : `Última atividade da IA há ${s.inactive} s`}
                        </p>
                      )}
                      <button disabled={busy} onClick={() => send("stop")}>
                        Pausar geração
                      </button>
                      <p>
                        Ao pausar, a resposta em andamento será descartada e
                        poderá ser cobrada.
                      </p>
                    </>
                  )}
                </div>
              )}
              {s.action === "restart" && (
                <p>
                  Os dados da mesa ou o destino mudaram. Reiniciar descarta as
                  etapas do rascunho.
                </p>
              )}
              {s.action &&
                (!review ? (
                  <button
                    disabled={
                      busy ||
                      !!error ||
                      (s.failure === "quota" && s.remaining === 0)
                    }
                    onClick={() => ask("start")}
                  >
                    {button}
                  </button>
                ) : (
                  <>
                    <h3>
                      {s.mode} · {s.model}
                    </h3>
                    {s.child && !mock && (
                      <p>
                        Modo infantil limitado a combinações de cenas
                        pré-aprovadas. O modelo recebe premissa, gênero, tom,
                        ambientação e contexto. Retomar pode gerar nova
                        cobrança. Recomenda-se revisão por um adulto.
                      </p>
                    )}
                    <p>
                      {mock
                        ? "Simulação local com dados de teste. Nenhuma chamada de rede."
                        : "Previsão de " +
                          s.calls +
                          (s.calls === 1 ? " chamada. " : " chamadas. ") +
                          (s.streaming
                            ? `Até ${s.timeout} s pelo primeiro trecho e ${s.idle} s sem atividade. `
                            : `Até ${s.timeout} s por chamada. `) +
                          "Até " +
                          s.cap +
                          " tokens de saída cada. " +
                          (s.remaining === null
                            ? "Sem limite diário de geração na Taverna."
                            : "Restam " +
                              s.remaining +
                              " tentativas hoje (UTC).")}
                    </p>
                    {!mock && (
                      <p>
                        {s.total
                          ? `Limite do lote de ${s.total} s. `
                          : "Sem limite de tempo total. "}
                        Você pode fechar o navegador.{" "}
                        {s.auto &&
                          "Se o servidor reiniciar, o lote ativo poderá repetir a chamada interrompida e gerar nova cobrança."}
                      </p>
                    )}
                    {!mock && (
                      <p>
                        {s.auto
                          ? `Até ${s.retries} novas tentativas por sequência de falhas. `
                          : "A geração pausa após cada chamada. "}
                        {s.incremental &&
                          !s.child &&
                          "Respostas cortadas podem exigir mais chamadas. "}
                        Cada chamada pode gerar cobrança.
                      </p>
                    )}
                    {!mock && !s.child && (
                      <p>
                        Serão enviados os dados da campanha, participantes,
                        nome, papel e habilidades do protagonista e contexto das
                        etapas anteriores. Uma etapa interrompida pode ser
                        cobrada novamente.
                      </p>
                    )}
                    {["docker", "remote"].includes(s.mode) && (
                      <p>
                        O provedor pode cobrar pelo uso e processar dados por
                        terceiros.
                      </p>
                    )}
                    <button disabled={busy} onClick={() => send("start")}>
                      {s.action === "restart"
                        ? "Confirmar descarte e reiniciar"
                        : s.action === "repair"
                          ? "Confirmar correção"
                          : "Confirmar e preparar"}
                    </button>
                    <button disabled={busy} onClick={() => ask("")}>
                      Voltar
                    </button>
                  </>
                ))}
            </>
          )}
          {(s.usage.tokens > 0 || s.usage.partial) && (
            <p>
              Tokens conhecidos da campanha · {s.usage.tokens}
              {s.usage.partial ? " (consumo incompleto)" : ""}
            </p>
          )}
        </>
      )}
    </div>
  );
}
