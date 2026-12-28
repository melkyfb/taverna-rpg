import { useEffect, useState } from "react";
import { request } from "./api";
import "./ai.css";

const roles = { gm: "Mestre", npc: "NPC", summary: "Resumo" };
const modes: Record<string, string> = {
  mock: "Simulado",
  remote: "Remoto",
  docker: "Docker externo",
  local: "Local",
  invalid: "Inválido",
};
const ops = { connect: "Conexão", generate: "Geração" };
type Role = keyof typeof roles;
type Operation = keyof typeof ops;
type Metric = { operation: Operation; mode: string; latency_ms: number | null };
type Attempt = Metric & {
  id: string;
  role: Role;
  model: string;
  started: string;
  status: string;
  text?: string;
};
type Usage = Metric & {
  attempts: number;
  failures: number;
  input: number | null;
  output: number | null;
  partial: boolean;
};
type Panel = {
  mode: string;
  revision: string;
  models: string[];
  inherited: boolean[];
  error: string | null;
  remaining: number;
  limit: number;
  reset: string;
  today: Usage[];
  last: Attempt | null;
  timeout: number;
  retries: number;
};
const errors: Record<string, string> = {
  running: "Em andamento",
  interrupted: "Teste interrompido",
  auth: "Autenticação rejeitada",
  missing: "Modelo não encontrado",
  unsupported: "Listagem não suportada",
  timeout: "Tempo esgotado",
  refused: "Requisição recusada",
  rate_limited: "Limite do provedor atingido",
  oversize: "Resposta muito longa",
  unavailable: "Provedor indisponível",
  malformed: "Resposta inválida",
};
function status(a: Attempt) {
  if (a.status !== "ok") return errors[a.status] || "Falha";
  if (a.mode === "mock")
    return a.operation === "connect" ? "Conexão simulada" : "Geração simulada";
  return a.operation === "connect" ? "Modelo encontrado" : "Geração concluída";
}
const ms = (n: number | null) => (n == null ? "—" : n + " ms");
const roleKeys = Object.keys(roles) as Role[];

export function Ai({ back }: { back: () => void }) {
  const [info, set] = useState<Panel>();
  const [role, choose] = useState<Role>("gm");
  const [busy, lock] = useState(false);
  const [error, warn] = useState("");
  const [result, show] = useState<Attempt>();
  async function refresh() {
    try {
      set(await request("/api/ai"));
    } catch {
      warn(
        "Não foi possível atualizar o painel. Verifique a conexão com a mesa.",
      );
    }
  }
  useEffect(() => {
    void refresh();
  }, []);
  async function test(operation: Operation) {
    if (!info || busy) return;
    const remote =
      ["remote", "docker"].includes(info.mode) && operation === "generate";
    const model = info.models[roleKeys.indexOf(role)];
    if (
      remote &&
      !confirm(
        "Enviar uma frase de teste ao provedor configurado? A geração pode ser cobrada.\n" +
          roles[role] +
          " · " +
          model +
          " · até 64 tokens de saída",
      )
    )
      return;
    lock(true);
    warn("");
    show(undefined);
    const id = crypto.randomUUID();
    try {
      const a = await request(
        "/api/ai/tests",
        {
          id,
          role,
          operation,
          revision: info.revision,
          confirmed: remote ? role : undefined,
        },
        10000 +
          info.timeout *
            1000 *
            (operation === "connect" ? 1 + info.retries : 1),
      );
      show(a);
    } catch (e) {
      const code = e instanceof Error ? e.message : "";
      if (code === "409")
        warn("A configuração mudou. Confira o modelo e confirme novamente.");
      else if (code === "429") warn("Limite diário de gerações atingido.");
      else if (code === "403")
        warn("Confirme o envio para o provedor configurado.");
      else {
        try {
          show(await request("/api/ai/tests/" + id));
        } catch {
          warn(
            "Não foi possível confirmar o teste. Confira o último diagnóstico antes de tentar novamente.",
          );
        }
      }
    } finally {
      await refresh();
      lock(false);
    }
  }
  const last = result || info?.last;
  const real = info?.mode !== "mock";
  return (
    <main className="ai">
      <header>
        <b>✧　TAVERNA RPG</b>
        <button className="reset" onClick={back}>
          Voltar à biblioteca
        </button>
      </header>
      <small>CONFIGURAÇÃO LOCAL</small>
      <h1>Inteligência artificial</h1>
      {error && <p role="alert">{error}</p>}
      {!info && !error && <p>Carregando painel…</p>}
      {info && (
        <>
          <div className="aiGrid">
            <section>
              <small>MODELOS　/　{modes[info.mode]}</small>
              {info.error ? (
                <p role="alert">
                  Confira {info.error} no arquivo .env e recrie o serviço app. A
                  mesa continua disponível.
                </p>
              ) : (
                <>
                  <dl>
                    {roleKeys.map((r, i) => (
                      <div key={r}>
                        <dt>{roles[r]}</dt>
                        <dd>
                          {info.models[i]}
                          {info.inherited[i] ? " · herdado do Mestre" : ""}
                        </dd>
                      </div>
                    ))}
                    <div>
                      <dt>Embeddings</dt>
                      <dd>Inativos</dd>
                    </div>
                  </dl>
                  <label>
                    Função
                    <select
                      value={role}
                      disabled={busy}
                      onChange={(e) => choose(e.target.value as Role)}
                    >
                      {roleKeys.map((r) => (
                        <option key={r} value={r}>
                          {roles[r]}
                        </option>
                      ))}
                    </select>
                  </label>
                  <p>
                    {!real
                      ? "Respostas simuladas. Nenhuma chamada ao provedor."
                      : ["remote", "docker"].includes(info.mode)
                        ? "A geração pode ser cobrada. Apenas uma frase de teste será enviada."
                        : "Ollama local · sem envio de dados da campanha."}
                  </p>
                  <div className="line">
                    <button
                      className="reset"
                      disabled={busy}
                      onClick={() => test("connect")}
                    >
                      Testar conexão
                    </button>
                    <button
                      disabled={busy || (real && info.remaining === 0)}
                      onClick={() => test("generate")}
                    >
                      Testar geração
                    </button>
                  </div>
                </>
              )}
            </section>
            <section aria-live="polite">
              <small>ÚLTIMO DIAGNÓSTICO</small>
              {busy ? (
                <p>Executando teste…</p>
              ) : last ? (
                <>
                  <h2>{status(last)}</h2>
                  <p>
                    {modes[last.mode]} · {ops[last.operation]} ·{" "}
                    {roles[last.role]}
                    <br />
                    {last.model} · {ms(last.latency_ms)}
                    <br />
                    {new Date(last.started).toLocaleString("pt-BR")}
                  </p>
                  {last.text && <blockquote>{last.text}</blockquote>}
                </>
              ) : (
                <p>Nenhum teste nesta sessão.</p>
              )}
              <h3>Gerações reais disponíveis</h3>
              <b>
                {info.remaining} de {info.limit}
              </b>
              <p>
                Limite compartilhado nesta instalação. Renovação em{" "}
                {info.reset.split("-").reverse().join("/")} às 00h UTC. Falhas
                também contam.
              </p>
            </section>
          </div>
          <div className="sectionTitle">
            <h2>Uso da sessão hoje · UTC</h2>
            <button
              className="reset"
              disabled={busy}
              onClick={() => {
                warn("");
                show(undefined);
                void refresh();
              }}
            >
              Atualizar
            </button>
          </div>
          {!info.today.length && <p>Não houve tentativas hoje.</p>}
          {info.today.map((row) => (
            <article key={row.operation + row.mode}>
              <b>
                {ops[row.operation]} · {modes[row.mode]}
              </b>
              <p>
                Tentativas: {row.attempts} · Falhas: {row.failures} · Latência
                média: {ms(row.latency_ms)}
              </p>
              {row.operation === "generate" && (
                <p>
                  Tokens de entrada: {row.input ?? "—"} · Saída:{" "}
                  {row.output ?? "—"}{" "}
                  {row.partial
                    ? row.input == null && row.output == null
                      ? "· Não informados"
                      : "· Totais parciais"
                    : ""}
                </p>
              )}
            </article>
          ))}
        </>
      )}
      {!info && error && (
        <button
          onClick={() => {
            warn("");
            void refresh();
          }}
        >
          Tentar novamente
        </button>
      )}
    </main>
  );
}
