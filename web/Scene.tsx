import { useState, useEffect, useRef } from "react";
import { Formula, Result, type Plan, type Roll } from "./Panels";
import { api } from "./api";
import "./scene.css";
export type Turn = {
  place: string;
  action: string;
  text: string;
  speaker?: string;
  note?: string;
  roll?: Roll;
  clue?: string;
  options: string[];
};
type State = {
  phase: string;
  clue?: string;
  note?: string;
  place?: string;
  seq: number;
  version: number;
  revision: string;
  model: string;
  mode: string;
  serial: number;
  cap: number;
  remaining: number;
  turns: Turn[];
  action: string;
  plan?: Plan;
  reason: string;
  investigate: boolean;
  roll?: Roll;
  failure: string;
  usage: { tokens: number; partial: boolean };
};
const consent = new Map<string, string>();
export function SceneTurn({ turn: t }: { turn: Turn }) {
  return (
    <article className="sceneTurn">
      {t.action && (
        <p className="player">
          <small>Você</small> {t.action}
        </p>
      )}
      {t.roll && <Result roll={t.roll} />}
      <small>{t.place}</small>
      <h3>{t.speaker || "Mestre"}</h3>
      <p>{t.text}</p>
      {t.note && (
        <p>
          <em>{t.note}</em>
        </p>
      )}
      {t.clue && <p className="clue">Pista encontrada · {t.clue}</p>}
    </article>
  );
}
export function Scene({
  id,
  version,
  refresh,
  unavailable,
}: {
  id: string;
  version: number;
  refresh: () => Promise<void>;
  unavailable: boolean;
}) {
  const path = "/" + id + "/scene";
  const [s, set] = useState<State>();
  const [review, ask] = useState(false);
  const [text, write] = useState("");
  const [choice, pick] = useState("");
  const [error, warn] = useState("");
  const [busy, lock] = useState(false);
  const [retry, again] = useState(0);
  const input = useRef<HTMLTextAreaElement>(null);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (unavailable) return;
    let active = true,
      timer: number;
    async function read() {
      try {
        const v: State = await api(path);
        if (!active) return;
        if (v.version !== version) {
          await refresh();
          return;
        }
        set(v);
        if (v.phase === "running") timer = window.setTimeout(read, 550);
      } catch {
        if (active) warn("Não foi possível recuperar a cena.");
      }
    }
    void read();
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [path, retry, version, unavailable]);
  useEffect(() => {
    if (s && consent.get(id) === s.revision && s.seq > 0) {
      if (s.phase === "ready") input.current?.focus({ preventScroll: true });
      else box.current?.focus({ preventScroll: true });
    }
  }, [s?.seq]);
  async function send(kind: string) {
    if (!s || busy) return;
    lock(true);
    warn("");
    try {
      const next: State = await api(path, {
        kind,
        id: crypto.randomUUID(),
        version: s.version,
        seq: s.seq,
        revision: s.revision,
        confirmed: true,
        text: kind === "act" ? text.trim() : "",
      });
      write("");
      pick("");
      set(next);
      again((x) => x + 1);
    } catch {
      warn("A mesa pode ter mudado. Atualize antes de enviar outra ação.");
    } finally {
      lock(false);
    }
  }
  if (unavailable)
    return <p>Confira o modelo real no painel de IA para acessar a partida.</p>;
  if (error)
    return (
      <p role="alert">
        {error}
        <button
          onClick={() => {
            warn("");
            set(undefined);
            again((x) => x + 1);
          }}
        >
          Atualizar mesa
        </button>
      </p>
    );
  if (!s) return <p>Recuperando a mesa…</p>;
  const phase = s.phase,
    turn = s.turns.at(-1),
    approved = consent.get(id) === s.revision;
  const first = phase === "idle",
    mock = s.mode === "mock";
  return (
    <div className="scene" tabIndex={-1} ref={box}>
      {s.turns.length > 1 && (
        <details>
          <summary>Turnos anteriores · {s.turns.length - 1}</summary>
          {s.turns.slice(0, -1).map((t, i) => (
            <SceneTurn key={i} turn={t} />
          ))}
        </details>
      )}
      {turn && <SceneTurn turn={turn} />}
      <fieldset disabled={busy}>
        {!approved || first ? (
          first && !review ? (
            <button onClick={() => ask(true)}>Iniciar aventura</button>
          ) : (
            <>
              <h3>
                {s.mode} · {s.model}
              </h3>
              <p>
                {mock
                  ? "Simulação isolada, sem chamadas de rede."
                  : "Ao jogar, você envia dados da campanha, ficha relevante, cena, ação e até seis turnos ao modelo. Pode haver processamento por terceiros e cobrança por abertura, ação, resultado e retomada. Cada envio autoriza uma chamada de até " +
                    s.cap +
                    " tokens de saída. A autorização termina ao recarregar."}
              </p>
              <p>
                A partida usa a revisão {s.serial} do dossiê. Edições
                posteriores ficam fora desta partida.
              </p>
              <button
                onClick={() => {
                  consent.set(id, s.revision);
                  ask(false);
                  if (first) void send("open");
                  else again((x) => x + 1);
                }}
              >
                {first ? "Confirmar e iniciar" : "Continuar partida"}
              </button>
              {first && (
                <button className="reset" onClick={() => ask(false)}>
                  Voltar
                </button>
              )}
            </>
          )
        ) : phase === "ready" && turn ? (
          <>
            <h3>O que você faz?</h3>
            <div className="choices">
              {turn.options.map((o) => (
                <button
                  key={o}
                  className="reset"
                  aria-pressed={choice === o}
                  onClick={() => {
                    write(o);
                    pick(o);
                    input.current?.focus();
                  }}
                >
                  {o}
                </button>
              ))}
            </div>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                if (text.trim()) void send("act");
              }}
            >
              <textarea
                ref={input}
                rows={2}
                aria-label="Sua ação"
                placeholder="Ou invente outra ideia…"
                maxLength={2000}
                value={text}
                onChange={(e) => {
                  write(e.target.value);
                  pick("");
                }}
              />
              <button disabled={!text.trim()}>OK</button>
            </form>
          </>
        ) : (
          <div role="status">
            {s.action && <p>Você · {s.action}</p>}
            {s.roll && (
              <>
                <Result roll={s.roll} />
                <p>
                  {s.place} · {s.note}
                </p>
                {s.clue && <p>Pista encontrada · {s.clue}</p>}
              </>
            )}
            {phase === "running" && <p>O Mestre está narrando…</p>}
            {phase === "paused" && (
              <>
                <button
                  className="reset"
                  onClick={() => send(s.roll ? "settle" : "cancel")}
                >
                  {s.roll ? "Manter resultado sem narração" : "Cancelar ação"}
                </button>
                <p>
                  {s.failure === "quota"
                    ? "Cota esgotada. Retome após 00h UTC."
                    : s.failure === "invalid" || s.failure === "malformed"
                      ? "Resposta incompatível com a cena."
                      : "Narração interrompida."}{" "}
                  A retomada preserva os dados e pode gerar nova cobrança.
                </p>
                <button onClick={() => send("resume")}>Retomar narração</button>
              </>
            )}
            {phase === "test" && s.plan && (
              <>
                <p>{s.reason}</p>
                <Formula plan={s.plan} />
                <p>
                  Sucesso permite {s.investigate ? "investigar" : "avançar"}.
                  Uma falha mantém a posição. Custos e críticos podem mudar a
                  narração.
                </p>
                <button onClick={() => send("roll")}>Rolar dados</button>
              </>
            )}
            {phase === "confirm" && (
              <button onClick={() => send("confirm")}>
                Confirmar investigação
              </button>
            )}
            {["confirm", "test"].includes(phase) && (
              <button className="reset" onClick={() => send("cancel")}>
                Desistir
              </button>
            )}
            {phase === "hidden" && (
              <button onClick={() => send("reveal")}>Revelar resultado</button>
            )}
          </div>
        )}
      </fieldset>
      {!mock && (
        <p className="meter">
          Restam {s.remaining} chamadas hoje (UTC) · {s.usage.tokens} tokens
          conhecidos {s.usage.partial && "· medição incompleta"}
        </p>
      )}
    </div>
  );
}
