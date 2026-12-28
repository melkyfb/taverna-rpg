import { Journal, type Book } from "./Journal";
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
type Person = { id: number; name: string };
type State = {
  journal?: Book;
  present?: Person;
  candidate?: Person;
  legacy: boolean;
  npcModel: string;
  vectors: {
    available: boolean;
    model: string;
    remaining: number;
    last?: string;
  };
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
const embeddingConsent = new Map<string, string>();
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
  const [talk, address] = useState(false);
  const [check, question] = useState(false);
  const [embed, opt] = useState(embeddingConsent.get(id));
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
  async function send(kind: string, target?: number, solution?: string) {
    if (!s || busy) return;
    lock(true);
    warn("");
    try {
      const next: State = await api(path, {
        kind,
        target,
        embed: s.vectors.available && embed === s.revision,
        id: crypto.randomUUID(),
        version: s.version,
        seq: s.seq,
        revision: s.revision,
        confirmed: true,
        text:
          solution ?? (kind === "act" || kind === "talk" ? text.trim() : ""),
      });
      write("");
      address(false);
      question(false);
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
            address(false);
            question(false);
            pick("");
            write("");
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
      {s.present && (
        <p>
          <small>Em cena · {s.present.name}</small>
        </p>
      )}
      <fieldset disabled={busy}>
        {s.journal && (
          <Journal
            key={s.seq}
            j={s.journal}
            send={send}
            play={approved && phase === "ready" && !s.legacy}
            mock={mock}
          />
        )}
        {s.vectors.available && !s.journal?.ending && (
          <label className="optin">
            <input
              type="checkbox"
              checked={embed === s.revision}
              onChange={(e) => {
                if (e.target.checked) {
                  embeddingConsent.set(id, s.revision);
                  opt(s.revision);
                } else {
                  embeddingConsent.delete(id);
                  opt(undefined);
                }
              }}
            />
            Ativar busca por significado nesta página com {s.vectors.model}.
            Cada envio pode compartilhar a consulta e até oito trechos
            autorizados com o provedor e gerar cobrança. Restam{" "}
            {s.vectors.remaining} chamadas hoje (UTC).
          </label>
        )}
        {!mock && (
          <p className="memoryStatus">
            {s.vectors.last === "hybrid"
              ? "Última busca · textual e semântica"
              : s.vectors.last === "unavailable"
                ? "Memória indisponível"
                : s.vectors.available &&
                    embed === s.revision &&
                    s.vectors.last === "text"
                  ? "Busca textual · vetores indisponíveis nesta consulta"
                  : "Busca textual"}
          </p>
        )}
        {s.journal?.ending ? null : !approved || first ? (
          first && !review ? (
            <button onClick={() => ask(true)}>Iniciar aventura</button>
          ) : (
            <>
              <h3>
                {s.mode} · Mestre {s.model} · NPC {s.npcModel}
              </h3>
              <p>
                {mock
                  ? "Simulação isolada, sem chamadas de rede."
                  : "O Mestre recebe dados da campanha, ficha relevante, cena, ação, até seis turnos e lembranças públicas. Um NPC recebe seu perfil, local, mensagem dirigida a ele e lembranças autorizadas. Pode haver processamento por terceiros e cobrança por abertura, ação, resultado e retomada. Cada envio autoriza uma geração de até " +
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
        ) : s.legacy ? (
          <>
            <p>
              Esta cena antiga não registrou testemunhas. Confirme quem está
              presente a partir de agora.
            </p>
            {s.candidate && (
              <button onClick={() => send("presence", s.candidate?.id)}>
                Confirmar presença de {s.candidate.name}
              </button>
            )}
            <button onClick={() => send("presence")}>Continuar a sós</button>
          </>
        ) : phase === "ready" &&
          (s.journal?.pending || s.journal?.armed) ? null : phase === "ready" &&
          turn ? (
          <>
            <h3>{talk ? "O que você diz?" : "O que você faz?"}</h3>
            <button
              className="reset"
              aria-pressed={!talk}
              onClick={() => {
                address(false);
                question(false);
              }}
            >
              Agir
            </button>
            {s.present && (
              <button
                className="reset"
                aria-pressed={talk}
                onClick={() => {
                  address(true);
                  question(false);
                  input.current?.focus();
                }}
              >
                Falar com {s.present.name}
              </button>
            )}
            <div className="choices">
              {turn.options
                .filter((o) => !talk && (o !== "Conversar" || !!s.present))
                .map((o) => (
                  <button
                    key={o}
                    className="reset"
                    aria-pressed={choice === o}
                    onClick={() => {
                      address(o === "Conversar");
                      question(false);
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
                if (!text.trim()) return;
                if (
                  !talk &&
                  s.present &&
                  !check &&
                  /^(eu )?(digo|falo|pergunto|conversar|perguntar|falar|conto|contar|["“])/i.test(
                    text.trim(),
                  )
                ) {
                  question(true);
                  return;
                }
                void send(
                  talk ? "talk" : "act",
                  talk ? s.present?.id : undefined,
                );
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
                  question(false);
                  write(e.target.value);
                  pick("");
                }}
              />
              <button disabled={!text.trim()}>
                {check ? "Enviar como ação" : "OK"}
              </button>
            </form>
            {check && (
              <p role="alert">
                Parece uma fala. Selecione Falar com {s.present?.name} para
                enviar ao personagem ou confirme como ação do Mestre.
              </p>
            )}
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
