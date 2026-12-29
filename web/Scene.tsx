import { RecoverPerson } from "./RecoverPerson";
import { Journal, type Book } from "./Journal";
import { useState, useEffect, useRef } from "react";
import { Formula, Result, type Plan, type Roll } from "./Panels";
import { api } from "./api";
import "./scene.css";
export type Turn = {
  recoverable?: boolean;
  place: string;
  action: string;
  text: string;
  speaker?: string;
  note?: string;
  roll?: Roll;
  clue?: string;
  options: string[];
};
type Named = { id: number; name: string };
type State = {
  journal?: Book;
  present?: Named;
  people?: Named[];
  world?: {
    at: number;
    places: Named[];
    exits: { id: number; name: string | null }[];
  };
  candidate?: Named;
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
  const [recipient, address] = useState<{
    target: number;
    seq: number;
    campaign: string;
  }>();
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
      if (kind !== "introduce") write("");
      const stillPresent = next.people ?? (next.present ? [next.present] : []);
      address(
        kind === "introduce" &&
          talk &&
          stillPresent.some((person) => person.id === talk.id)
          ? { target: talk.id, seq: next.seq, campaign: id }
          : undefined,
      );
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
            address(undefined);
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
  const people = s.people ?? (s.present ? [s.present] : []);
  const talk =
    recipient?.campaign === id && recipient.seq === s.seq
      ? people.find((person) => person.id === recipient.target)
      : undefined;
  const world = s.world;
  const canExplore =
    approved &&
    phase === "ready" &&
    !s.legacy &&
    !s.journal?.pending &&
    !s.journal?.armed &&
    !s.journal?.ending;
  function renderTurn(t: Turn, index: number) {
    return (
      <div key={index}>
        <SceneTurn turn={t} />
        {canExplore && t.recoverable && (
          <RecoverPerson
            key={s?.seq}
            text={t.text}
            people={people}
            busy={busy}
            onConfirm={(label) => send("introduce", index, label)}
          />
        )}
      </div>
    );
  }
  const first = phase === "idle",
    mock = s.mode === "mock";
  return (
    <div className="scene" tabIndex={-1} ref={box}>
      {s.turns.length > 1 && (
        <details>
          <summary>Turnos anteriores · {s.turns.length - 1}</summary>
          {s.turns.slice(0, -1).map(renderTurn)}
        </details>
      )}
      {turn && renderTurn(turn, s.turns.length - 1)}
      {people.length > 0 && (
        <p>
          <small>
            Em cena · {people.map((person) => person.name).join(" e ")}
          </small>
        </p>
      )}
      <fieldset disabled={busy}>
        {world && !first && world.places.length > 0 && (
          <section className="routes" aria-label="Mapa da aventura">
            <details>
              <summary>Lugares descobertos · {world.places.length}</summary>
              <ul>
                {world.places.map((place) => (
                  <li
                    key={place.id}
                    aria-current={
                      place.id === world.at ? "location" : undefined
                    }
                  >
                    {place.name}
                    {place.id === world.at && " · Você está aqui"}
                  </li>
                ))}
              </ul>
            </details>
            {world.exits.length > 0 && (
              <>
                <small>Saídas daqui</small>
                <div className="choices">
                  {world.exits.map((exit) =>
                    canExplore && exit.name ? (
                      <button
                        key={exit.id}
                        className="reset"
                        onClick={() => send("travel", exit.id)}
                      >
                        Ir para {exit.name}
                      </button>
                    ) : (
                      <span key={exit.id}>
                        {exit.name ??
                          "Caminho desconhecido · experimente caminhar"}
                      </span>
                    ),
                  )}
                </div>
              </>
            )}
          </section>
        )}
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
            <div className="choices speakers">
              <button
                className="reset"
                aria-pressed={!talk}
                onClick={() => {
                  address(undefined);
                  question(false);
                }}
              >
                Agir
              </button>
              {people.map((person) => (
                <button
                  key={person.id}
                  className="reset"
                  aria-pressed={talk?.id === person.id}
                  onClick={() => {
                    address({ target: person.id, seq: s.seq, campaign: id });
                    question(false);
                    input.current?.focus();
                  }}
                >
                  Falar com {person.name}
                </button>
              ))}
            </div>
            <div className="choices">
              {turn.options
                .filter((o) => !talk && o !== "Conversar")
                .map((o) => (
                  <button
                    key={o}
                    className="reset"
                    aria-pressed={choice === o}
                    onClick={() => {
                      address(undefined);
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
                if (!text.trim() || (recipient && !talk)) return;
                if (
                  !talk &&
                  people.length > 0 &&
                  !check &&
                  /\bpergunto\b|^o que voc[eê](?:\s|[?!]|$)|^(eu )?(digo|falo|pergunto|conversar|perguntar|falar|conto|contar|["“])/i.test(
                    text.trim(),
                  )
                ) {
                  question(true);
                  return;
                }
                void send(talk ? "talk" : "act", talk?.id);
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
              <button disabled={!text.trim() || (!!recipient && !talk)}>
                {check ? "Enviar como ação" : "OK"}
              </button>
            </form>
            {check && (
              <p role="alert">
                Parece uma fala. Selecione{" "}
                {people.length === 1
                  ? "Falar com " + people[0].name
                  : "um personagem"}{" "}
                para enviar ao personagem ou confirme como ação do Mestre.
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
                  {s.failure === "repeated"
                    ? "O Mestre repetiu a narração. Sua ação está em pausa. Retomar pode consumir mais uma chamada da cota."
                    : s.failure === "quota"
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
