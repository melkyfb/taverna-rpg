import { RecoverPerson } from "./RecoverPerson";
import { Journal, type Book } from "./Journal";
import {
  useState,
  useEffect,
  useLayoutEffect,
  useRef,
  type ReactNode,
} from "react";
import { Formula, Result, type Plan, type Roll } from "./Panels";
import { NarrativeStyle, type Style } from "./NarrativeStyle";
import { api, saveNarrativeStyle } from "./api";
import "./scene.css";
export type Turn = {
  origin?: string;
  messages?: {
    role: "gm" | "npc";
    speakerId: number | null;
    name: string;
    text: string;
  }[];
  generationCount?: number;
  stopReason?: string;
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
  groupCap: number;
  groupAvailable: boolean;
  canDescribe: boolean;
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
type GroupConsent = { revision: string; limit: number };
const groupConsent = new Map<string, GroupConsent>();

function stopMessage(reason: string) {
  switch (reason) {
    case "quota":
      return "cota diária esgotada";
    case "timeout":
    case "upstream_timeout":
      return "tempo esgotado";
    case "interrupted":
      return "geração interrompida";
    case "truncated":
      return "resposta incompleta";
    case "invalid":
    case "malformed":
      return "resposta incompatível com a cena";
    default:
      return "falha na geração";
  }
}

function Message({
  name,
  player = false,
  children,
}: {
  name: string;
  player?: boolean;
  children: ReactNode;
}) {
  return (
    <div className={player ? "message own" : "message"}>
      {!player && (
        <span
          className={name === "Mestre" ? "avatar gm" : "avatar"}
          aria-hidden="true"
        >
          {name === "Mestre" ? "✦" : name.slice(0, 1).toUpperCase()}
        </span>
      )}
      <div className="messageBody">
        <small>{name}</small>
        {children}
      </div>
    </div>
  );
}
export function SceneTurn({
  turn: t,
  tools,
}: {
  turn: Turn;
  tools?: ReactNode;
}) {
  return (
    <article className="sceneTurn">
      {t.action && (
        <Message name={t.speaker ? "Você → " + t.speaker : "Você"} player>
          <p>{t.action}</p>
        </Message>
      )}
      {t.roll && <Result roll={t.roll} />}
      <Message name={t.speaker || (t.origin === "system" ? "Mesa" : "Mestre")}>
        {tools}
        <p>{t.text}</p>
        {t.note && (
          <p>
            <em>{t.note}</em>
          </p>
        )}
        {t.clue && <p className="clue">Pista encontrada · {t.clue}</p>}
      </Message>
      {t.messages?.map((message, index) => (
        <Message
          key={index}
          name={message.role === "gm" ? "Mestre" : message.name}
        >
          <p>{message.text}</p>
        </Message>
      ))}
      {t.generationCount != null && (
        <div className="turnUsage">
          {t.generationCount} {t.generationCount === 1 ? "geração" : "gerações"}
          {t.stopReason && " · Cena parcial por " + stopMessage(t.stopReason)}
        </div>
      )}
    </article>
  );
}
export function Scene({
  config,
  shield,
  id,
  version,
  refresh,
  unavailable,
}: {
  id: string;
  version: number;
  refresh: () => Promise<void>;
  config: import("./Library").Config;
  shield: ReactNode;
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
  const [group, setGroup] = useState(groupConsent.get(id));
  const [embed, opt] = useState(embeddingConsent.get(id));
  const [text, write] = useState("");
  const [choice, pick] = useState("");
  const [error, warn] = useState("");
  const [busy, lock] = useState(false);
  const [retry, again] = useState(0);
  const [styleStatus, setStyleStatus] = useState<"saved" | "error">();
  const [panel, showPanel] = useState(false);
  const [away, showLatest] = useState(false);
  const log = useRef<HTMLDivElement>(null);
  const suggestions = useRef<HTMLDetailsElement>(null);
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
        if (v.phase === "ready" && v.turns.at(-1)?.speaker) {
          address((previous) =>
            previous?.campaign === id &&
            previous.seq + 1 === v.seq &&
            v.people?.some(
              (person) =>
                person.id === previous.target &&
                person.name === v.turns.at(-1)?.speaker,
            )
              ? { ...previous, seq: v.seq }
              : previous,
          );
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
  const approved = !!s && consent.get(id) === s.revision;
  const allowed =
    group && group === groupConsent.get(id) && group.revision === s?.revision
      ? group.limit
      : undefined;
  const maxCalls =
    s && s.mode !== "mock"
      ? Math.min(s.groupAvailable ? s.groupCap : 1, s.remaining, allowed ?? s.groupCap)
      : 0;
  function latest() {
    const node = log.current;
    if (node) node.scrollTop = node.scrollHeight;
    showLatest(false);
  }
  useLayoutEffect(() => {
    if (panel) return;
    latest();
    const thread = log.current;
    const reply = thread?.querySelector(
      ":scope > div:last-child .sceneTurn > .message:not(.own)",
    );
    if (thread && reply) {
      const offset =
        reply.getBoundingClientRect().top - thread.getBoundingClientRect().top;
      if (offset < 0) thread.scrollTop += offset;
    }
  }, [s?.turns.length, s?.phase, approved, panel]);
  useEffect(() => {
    if (
      (approved && (s?.journal?.pending || s?.journal?.armed)) ||
      s?.journal?.ending
    ) {
      showPanel(true);
      box.current?.querySelector(".adventurePanel")?.scrollTo(0, 0);
    }
  }, [s?.seq, approved]);
  async function changeStyle(style: Style) {
    if (busy) return;
    lock(true);
    setStyleStatus(undefined);
    try {
      await saveNarrativeStyle(id, version, style);
      await refresh();
      setStyleStatus("saved");
    } catch {
      setStyleStatus("error");
    } finally {
      lock(false);
    }
  }
  async function send(kind: string, target?: number, solution?: string) {
    if (!s || busy || s.phase === "running") return;
    setStyleStatus(undefined);
    if (suggestions.current) suggestions.current.open = false;
    lock(true);
    warn("");
    try {
      const next: State = await api(path, {
        kind,
        target,
        groupLimit:
          allowed &&
          maxCalls > 1 &&
          (kind === "open" || kind === "act") &&
          target == null
            ? allowed
            : undefined,
        embed: s.vectors.available && embed === s.revision,
        id: crypto.randomUUID(),
        version: s.version,
        seq: s.seq,
        revision: s.revision,
        confirmed: true,
        text:
          solution ?? (kind === "act" || kind === "talk" ? text.trim() : ""),
      });
      if (kind === "act" || kind === "talk") write("");
      if (
        !next.journal?.pending &&
        !next.journal?.armed &&
        !next.journal?.ending
      )
        showPanel(false);
      const stillPresent = next.people ?? (next.present ? [next.present] : []);
      address(
        (kind === "introduce" || kind === "talk") &&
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
    return (
      <>
        <p>Confira o modelo real no painel de IA para acessar a partida.</p>
        {shield}
      </>
    );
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
  const blocked = busy || version !== s.version;
  const phase = s.phase,
    turn = s.turns.at(-1);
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
        {(index === 0 || t.place !== s!.turns[index - 1].place) && (
          <div className="arrival">{t.place}</div>
        )}
        <SceneTurn
          turn={t}
          tools={
            canExplore &&
            t.recoverable && (
              <RecoverPerson
                key={s?.seq}
                text={t.text}
                people={people}
                busy={blocked}
                onConfirm={(label) => send("introduce", index, label)}
              />
            )
          }
        />
        {canExplore && s?.canDescribe && index === s.turns.length - 1 && (
          <button
            className="reset"
            disabled={blocked}
            onClick={() => send("describe")}
          >
            Descrever o local · IA
          </button>
        )}
      </div>
    );
  }
  const first = phase === "idle",
    mock = s.mode === "mock";
  const live = !first;
  const groupOption = !mock && !s.journal?.ending && (
    <div className="groupOption">
      {(maxCalls > 1 || allowed) && (
        <label className="optin">
          <input
            type="checkbox"
            checked={!!allowed}
            disabled={phase === "running"}
            onChange={(e) => {
              if (e.target.checked) {
                const permission = { revision: s.revision, limit: maxCalls };
                groupConsent.set(id, permission);
                setGroup(permission);
              } else {
                groupConsent.delete(id);
                setGroup(undefined);
              }
            }}
          />
          Permitir falas em grupo
        </label>
      )}
      <p>
        {allowed && allowed > maxCalls &&
          `Você autorizou até ${allowed} gerações por envio ao Mestre. `}
        {maxCalls > 1
          ? `Em grupo, agora são possíveis até ${maxCalls} gerações por envio ao Mestre. Os presentes podem ouvir trechos públicos da ação e da cena. Sem grupo ou em mensagem individual, até 1 geração.`
          : maxCalls === 1
            ? "Agora, até 1 geração por envio."
            : "Cota diária esgotada."}{" "}
        Cada tentativa conta na cota e pode gerar cobrança.
      </p>
    </div>
  );
  function choose(value: string) {
    address(
      value === ""
        ? undefined
        : { target: Number(value), seq: s!.seq, campaign: id },
    );
    pick("");
    question(false);
    input.current?.focus({ preventScroll: true });
  }
  return (
    <div
      className={live ? "scene chatLive" : "scene"}
      data-panel={panel}
      tabIndex={-1}
      ref={box}
    >
      {live && (
        <div className="chatHeading">
          <div>
            <small>{s.place || turn?.place || "Mesa"}</small>
            <h2>{config.name}</h2>
          </div>
          <button
            className="reset panelSwitch"
            onClick={() => showPanel(!panel)}
          >
            {panel ? "Voltar ao chat" : "Aventura"}
          </button>
        </div>
      )}
      <div className="chatColumn">
        {live && (
          <div
            className="thread"
            role="log"
            aria-label="Conversa da aventura"
            ref={log}
            onScroll={(e) => {
              const el = e.currentTarget;
              showLatest(
                el.scrollHeight - el.scrollTop - el.clientHeight > 100,
              );
            }}
          >
            {s.turns.map(renderTurn)}
            {s.action && phase !== "ready" && (
              <Message name="Você" player>
                <p>{s.action}</p>
              </Message>
            )}
          </div>
        )}
        {live && away && (
          <button className="jump reset" onClick={latest}>
            Última mensagem ↓
          </button>
        )}
        <fieldset className="composer" disabled={blocked}>
          {live &&
            (s.journal?.pending || s.journal?.armed || s.journal?.ending) && (
              <button
                className="reset panelSwitch"
                onClick={() => showPanel(true)}
              >
                Ver diário
              </button>
            )}
          {phase === "running" && !approved && (
            <p role="status">Aguardando resposta…</p>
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
                    : "O Mestre recebe dados da campanha, ficha relevante, cena, ação, até seis turnos e lembranças públicas. Cada personagem ou companheiro recebe seu perfil, local, a mensagem dirigida a ele e suas lembranças autorizadas. Pode haver processamento por terceiros e cobrança por abertura, ação, resultado e retomada. Cada geração usa até " +
                      s.cap +
                      " tokens de saída. A autorização vale para esta campanha até recarregar a página."}
                </p>
                {groupOption}
                <p>
                  A partida usa a revisão {s.serial} do dossiê. Edições
                  posteriores ficam fora desta partida.
                </p>
                <button
                  onClick={() => {
                    consent.set(id, s.revision);
                    ask(false);
                    if (first) void send("open");
                    else {
                      showPanel(false);
                      again((x) => x + 1);
                    }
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
            (s.journal?.pending || s.journal?.armed) ? null : phase ===
              "ready" && turn ? (
            <>
              <div className="writeBar">
                <label>
                  Para{" "}
                  <select
                    aria-label="Destinatário"
                    value={talk?.id ?? ""}
                    onChange={(e) => choose(e.target.value)}
                  >
                    <option value="">Mestre</option>
                    {people.map((who) => (
                      <option key={who.id} value={who.id}>
                        {who.name}
                      </option>
                    ))}
                  </select>
                </label>
                {!talk && (
                  <details ref={suggestions} className="quick">
                    <summary>Sugestões</summary>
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
                              if (suggestions.current)
                                suggestions.current.open = false;
                              pick(o);
                              input.current?.focus();
                            }}
                          >
                            {o}
                          </button>
                        ))}
                    </div>
                  </details>
                )}
              </div>
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  if (busy || !text.trim() || (recipient && !talk)) return;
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
                  onKeyDown={(e) => {
                    if (
                      e.key === "Enter" &&
                      !e.shiftKey &&
                      !e.nativeEvent.isComposing &&
                      !window.matchMedia("(pointer: coarse)").matches
                    ) {
                      e.preventDefault();
                      e.currentTarget.form?.requestSubmit();
                    }
                  }}
                  aria-label="Sua ação"
                  placeholder={
                    talk
                      ? "Escreva para " + talk.name + "…"
                      : "O que você faz ou diz?"
                  }
                  maxLength={2000}
                  value={text}
                  onChange={(e) => {
                    question(false);
                    write(e.target.value);
                    pick("");
                  }}
                />
                <button
                  className="sendChat"
                  title="Enviar mensagem"
                  disabled={busy || !text.trim() || (!!recipient && !talk)}
                >
                  {check ? (
                    "Enviar como ação"
                  ) : (
                    <>
                      <span aria-hidden="true">↑</span>
                      <span className="sr">Enviar</span>
                    </>
                  )}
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
              {s.roll && (
                <>
                  <Result roll={s.roll} />
                  <p>
                    {s.place} · {s.note}
                  </p>
                  {s.clue && <p>Pista encontrada · {s.clue}</p>}
                </>
              )}
              {phase === "running" && <p>Aguardando resposta…</p>}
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
                  <button onClick={() => send("resume")}>
                    Retomar narração
                  </button>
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
                <button onClick={() => send("reveal")}>
                  Revelar resultado
                </button>
              )}
            </div>
          )}
        </fieldset>
      </div>
      <fieldset
        className="adventurePanel"
        aria-label="Painel da aventura"
        disabled={blocked}
      >
        {s.journal && (
          <Journal
            key={s.seq}
            j={s.journal}
            send={send}
            play={approved && phase === "ready" && !s.legacy}
            mock={mock}
          />
        )}
        {live && (
          <div className="cast">
            <h3>Em cena</h3>
            {canExplore ? (
              <>
                {" "}
                <div className="choices speakers">
                  <button
                    className="reset"
                    aria-pressed={!talk}
                    onClick={() => {
                      address(undefined);
                      showPanel(false);
                      question(false);
                    }}
                  >
                    Mestre
                  </button>
                  {people.map((person) => (
                    <button
                      key={person.id}
                      className="reset"
                      aria-pressed={talk?.id === person.id}
                      onClick={() => {
                        showPanel(false);
                        address({
                          target: person.id,
                          seq: s.seq,
                          campaign: id,
                        });
                        question(false);
                        input.current?.focus();
                      }}
                    >
                      Falar com {person.name}
                    </button>
                  ))}
                </div>
              </>
            ) : (
              people.map((who) => <p key={who.id}>{who.name}</p>)
            )}
          </div>
        )}
        {world && !first && world.places.length > 0 && (
          <div className="routes" aria-label="Mapa da aventura">
            <details open>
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
          </div>
        )}
        <details className="tableSettings">
          <summary>Configurações da mesa</summary>
          {approved && live && groupOption}
          <p>Tom · {config.tone}</p>
          <NarrativeStyle
            value={config.narrativeStyle}
            disabled={
              blocked ||
              config.audience === "infantil" ||
              (!first && phase !== "ready") ||
              !!s.journal?.pending ||
              !!s.journal?.armed ||
              !!s.journal?.ending
            }
            onChange={changeStyle}
          />
          {styleStatus === "saved" && (
            <p role="status">Estilo salvo para a próxima narração.</p>
          )}
          {styleStatus === "error" && (
            <p role="alert">
              Não foi possível confirmar o estilo. Atualize a mesa.
            </p>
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

          {!mock && (
            <p className="meter">
              Restam {s.remaining} chamadas hoje (UTC) · {s.usage.tokens} tokens
              conhecidos {s.usage.partial && "· medição incompleta"}
            </p>
          )}
        </details>
        {shield}
      </fieldset>
    </div>
  );
}
