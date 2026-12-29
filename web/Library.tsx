import { NarrativeStyle, styles, type Style } from "./NarrativeStyle";
import { Ai } from "./Ai";
import { useEffect, useRef, useState } from "react";
import type { Room } from "./Panels";
import { api } from "./api";
import "./library.css";

export type Person = { name: string; role: "player" | "companion" };
export type Config = {
  name: string;
  genre: string;
  tone: string;
  narrativeStyle?: Style;
  setting: string;
  premise: string;
  system: string;
  difficulty: string;
  audience: string;
  participants: Person[];
};
type Entry = {
  id: string;
  name: string;
  genre: string;
  system?: string;
  demo: boolean;
  snapshot: unknown;
  started: boolean;
  opened: string | null;
  ready: boolean;
  pending: boolean;
};
const blank: Config = {
  name: "",
  genre: "Fantasia",
  tone: "Aventura",
  narrativeStyle: "immersive",
  setting: "",
  premise: "",
  system: "",
  difficulty: "normal",
  audience: "",
  participants: [],
};
const person = (): Person => ({ name: "", role: "player" });
const role = (p: Person) =>
  p.role === "player" ? "Jogador local" : "Companheiro";
const title = (e: Entry) =>
  e.pending ? "Teste pendente" : e.ready ? "Ficha pronta" : "Sem ficha";

export function leave(dirty: boolean) {
  return !dirty || confirm("Descartar as alterações não salvas?");
}
export function useDraft(dirty: boolean) {
  useEffect(() => {
    if (!dirty) return;
    const prevent = (e: BeforeUnloadEvent) => {
      e.preventDefault();
      e.returnValue = true;
    };
    window.addEventListener("beforeunload", prevent);
    return () => window.removeEventListener("beforeunload", prevent);
  }, [dirty]);
}
function Coast() {
  return (
    <svg className="coast" aria-hidden="true" viewBox="0 0 430 174">
      <defs>
        <linearGradient id="sun" x2="0" y2="1">
          <stop stopColor="#f8d387" />
          <stop offset="1" stopColor="#b87540" />
        </linearGradient>
      </defs>
      <circle
        cx="251"
        cy="86"
        r="70"
        fill="none"
        stroke="#9c8756"
        strokeDasharray="1 5"
      />
      <circle cx="251" cy="86" r="59" fill="url(#sun)" />
      <path
        fill="#527164"
        d="M0 147L96 70 129 87 189 33 233 82 254 70 335 127 397 93 430 140V174H0Z"
      />
      <path
        fill="#355548"
        d="M0 139L101 84 145 101 189 33 169 86 225 117 270 93 337 135 430 61V174H0Z"
      />
      <path
        fill="#19352e"
        d="M0 134L93 106 197 128 273 118 330 77 377 97 430 67V174H0Z"
      />
      <g fill="#0e221d">
        <path d="M0 174L112 146 185 151 235 145 288 115 361 100 430 129V174Z" />
        <path d="M301 120V75H297L308 51 320 75H316V87H326V56H320L337 21 353 56H348V84H357V70H353L364 47 375 70H371V123Z" />
        <path d="M336 25V8L361 14 338 18V25Z" />
        {Array.from({ length: 15 }, (_, i) => (
          <path
            key={i}
            transform={
              "translate(" +
              (i < 10 ? i * 16 + 36 : 388 + (i - 10) * 10) +
              " " +
              (i < 10 ? 158 : 144) +
              ") scale(" +
              (0.38 + ((i * 7) % 11) / 14) +
              ")"
            }
            d="M-14 0L-6 -19H-11L-4 -34H-8L0 -62 8 -34H4L11 -19H6L14 0Z"
          />
        ))}
      </g>
      <path
        stroke="#f4c771"
        strokeWidth="3"
        d="M336 63v8m-28 10v6m56-11v6m-24 11v8"
      />
      <path
        fill="none"
        stroke="#263d32"
        strokeWidth="2"
        d="M215 49q6 -1 10 5q1 -5 9 -7m5 17q4 -1 8 3q1 -4 6 -5"
      />
    </svg>
  );
}
function PersonFields({
  p,
  change,
}: {
  p: Person;
  change: (next: Person) => void;
}) {
  return (
    <div className="grid two">
      <label>
        Nome do participante
        <input
          required
          pattern=".*\S.*"
          maxLength={80}
          value={p.name}
          onChange={(e) => change({ ...p, name: e.target.value })}
        />
      </label>
      <label>
        Papel
        <select
          value={p.role}
          onChange={(e) =>
            change({ ...p, role: e.target.value as Person["role"] })
          }
        >
          <option value="player">Jogador local</option>
          <option value="companion">Companheiro</option>
        </select>
      </label>
    </div>
  );
}
function Summary({ cfg }: { cfg: Config }) {
  const first = cfg.participants.find((p) => p.role === "player");
  return (
    <div className="summary">
      <h2>{cfg.name}</h2>
      <dl>
        {Object.entries({
          Gênero: cfg.genre,
          Tom: cfg.tone,
          "Estilo de narração": styles[cfg.narrativeStyle ?? "immersive"].name,
          Sistema: cfg.system,
          Público: cfg.audience,
          Dificuldade: cfg.difficulty,
          Ambientação: cfg.setting,
          Premissa: cfg.premise,
        }).map(([label, value]) => (
          <div key={label}>
            <dt>{label}</dt>
            <dd>{value || "Não definida"}</dd>
          </div>
        ))}
      </dl>
      <h3>Participantes</h3>
      {!cfg.participants.length && <p>Nenhum participante cadastrado.</p>}
      {cfg.participants.map((p, i) => (
        <p key={i}>
          {p.name} · {role(p)} · {p === first ? "Protagonista" : "Planejado"}
        </p>
      ))}
    </div>
  );
}
export function Details({
  room,
  send,
  dirty,
  blocked,
}: {
  room: Room;
  send: (o: object) => void;
  dirty: (v: boolean) => void;
  blocked: boolean;
}) {
  const [p, set] = useState<Person>(person);
  if (!room.config)
    return (
      <>
        <h2>Demonstração</h2>
        <p>
          A Chave da Taverna · {room.sheet?.name || "Sem ficha"} ·{" "}
          {room.sheet?.system || "Sistema livre"}
        </p>
      </>
    );
  return (
    <>
      <Summary cfg={room.config} />
      {blocked ? (
        <p>Conclua o teste pendente antes de adicionar participantes.</p>
      ) : (
        <>
          <h3>Novo participante</h3>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              send({ kind: "participant", person: p });
            }}
          >
            <PersonFields
              p={p}
              change={(v) => {
                set(v);
                dirty(true);
              }}
            />
            <button>Adicionar participante</button>
          </form>
        </>
      )}
    </>
  );
}

function Wizard({
  edit,
  cancel,
  save,
  busy,
  error,
}: {
  edit: (v: boolean) => void;
  cancel: () => void;
  save: (cfg: Config) => void;
  busy: boolean;
  error: string;
}) {
  const [cfg, set] = useState(blank);
  const [review, show] = useState(false);
  const changed = cfg !== blank;
  useEffect(() => {
    edit(changed);
  }, [changed, edit]);
  function field(
    key: keyof Omit<Config, "participants" | "narrativeStyle">,
    label: string,
    max: number,
    choices?: string[],
  ) {
    const value = cfg[key];
    const edit = (s: string) => set({ ...cfg, [key]: s });
    return (
      <label>
        {label}
        {choices ? (
          <select required value={value} onChange={(e) => edit(e.target.value)}>
            <option value="" disabled>
              Escolha…
            </option>
            {choices.map((c) => (
              <option value={c} key={c}>
                {c}
              </option>
            ))}
          </select>
        ) : max > 80 ? (
          <textarea
            rows={3}
            maxLength={max}
            value={value}
            onChange={(e) => edit(e.target.value)}
          />
        ) : (
          <input
            required
            pattern=".*\S.*"
            maxLength={max}
            value={value}
            onChange={(e) => edit(e.target.value)}
          />
        )}
      </label>
    );
  }
  function roster(participants: Person[]) {
    set({ ...cfg, participants });
  }
  return (
    <fieldset disabled={busy} className="panel">
      <small>{review ? "02　/　REVISÃO" : "01　/　NOVA CAMPANHA"}</small>
      {review ? (
        <>
          <Summary cfg={cfg} />
          <p>
            Você poderá adicionar participantes depois. O sistema e a premissa
            ficam definidos ao criar.
          </p>
          <div className="line">
            <button onClick={() => save(cfg)}>Criar campanha</button>
            <button className="reset" onClick={() => show(false)}>
              Voltar
            </button>
          </div>
        </>
      ) : (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            show(true);
            window.scrollTo(0, 0);
          }}
        >
          <h2>Prepare sua mesa</h2>
          {field("name", "Nome da campanha", 80)}
          <div className="grid two">
            {field("genre", "Gênero", 60)}
            {field("tone", "Tom", 60)}
            {field("audience", "Público", 0, ["infantil", "adulto"])}
            {field("system", "Sistema", 0, ["D20", "2D6"])}
          </div>
          <NarrativeStyle
            value={cfg.narrativeStyle}
            disabled={busy || cfg.audience === "infantil"}
            onChange={(narrativeStyle) => set({ ...cfg, narrativeStyle })}
          />
          {field("difficulty", "Dificuldade", 0, [
            "fácil",
            "normal",
            "difícil",
          ])}
          {field("setting", "Ambientação (opcional)", 500)}
          {field("premise", "Premissa (opcional)", 2000)}
          <h3>Participantes</h3>
          <p>
            O primeiro jogador local será o protagonista. Só ele terá ficha
            jogável nesta versão. Companheiros acompanham as viagens e respondem
            no chat quando você fala com eles.
          </p>
          {cfg.participants.map((p, i) => (
            <div key={i} className="person">
              <PersonFields
                p={p}
                change={(v) =>
                  roster(cfg.participants.map((x, j) => (i === j ? v : x)))
                }
              />
              <button
                className="reset"
                type="button"
                onClick={() =>
                  roster(cfg.participants.filter((_, j) => i !== j))
                }
              >
                Remover
              </button>
            </div>
          ))}
          <button
            type="button"
            className="reset"
            onClick={() => roster([...cfg.participants, person()])}
          >
            Adicionar participante
          </button>
          <div className="line">
            <button>Revisar campanha</button>
            <button
              className="reset"
              type="button"
              onClick={() => {
                if (leave(changed)) cancel();
              }}
            >
              Cancelar
            </button>
          </div>
        </form>
      )}
      {error && <p role="alert">{error}</p>}
    </fieldset>
  );
}

export function Library({
  edit,
  created,
}: {
  edit: (v: boolean) => void;
  created: (id: string) => void;
}) {
  const [list, set] = useState<Entry[]>();
  const [ai, configure] = useState(false);
  const [wizard, start] = useState(false);
  const [error, warn] = useState("");
  const [busy, lock] = useState(false);
  const request = useRef<{ key: string; id: string }>(
    JSON.parse(sessionStorage.getItem("creating") || '{"key":"","id":""}'),
  );
  function load() {
    warn("");
    api("")
      .then(set)
      .catch(() => warn("Não foi possível abrir a biblioteca."));
  }
  useEffect(load, []);
  async function save(cfg?: Config) {
    if (busy) return;
    lock(true);
    warn("");
    const key = JSON.stringify(cfg || null);
    if (request.current.key !== key)
      request.current = { key, id: crypto.randomUUID() };
    try {
      sessionStorage.setItem("creating", JSON.stringify(request.current));
      const r = await api("", {
        request_id: request.current.id,
        kind: cfg ? "campaign" : "demo",
        config: cfg,
      });
      sessionStorage.removeItem("creating");
      created(r.id);
    } catch {
      warn(
        "Não foi possível confirmar a criação. Confira os dados ou tente novamente.",
      );
      lock(false);
    }
  }
  const [notice, notify] = useState("");
  const [selection, select] = useState<{
    entry: Entry;
    action: "reset" | "delete";
  }>();
  const dialog = useRef<HTMLDialogElement>(null);
  const [confirmation, typeName] = useState("");
  const deleting = selection?.action === "delete";
  function review(entry: Entry, action: "reset" | "delete") {
    notify("");
    warn("");
    typeName("");
    select({ entry, action });
    dialog.current?.showModal();
  }
  async function manage() {
    if (!selection || busy) return;
    const { entry, action } = selection;
    if (deleting && confirmation !== entry.name) return;
    lock(true);
    try {
      await api("/" + entry.id + "/manage", {
        action,
        snapshot: entry.snapshot,
        name: deleting ? confirmation : entry.name,
      });
      if (deleting) set((prev) => prev?.filter((item) => item.id !== entry.id));
      notify(
        deleting
          ? "Campanha deletada."
          : "Partida reiniciada. Abra a campanha para começar.",
      );
    } catch (e) {
      warn(
        e instanceof Error && e.message === "409"
          ? "A campanha mudou ou está ocupada. Confira a biblioteca e tente novamente."
          : "Não foi possível confirmar a operação. Recarregue a biblioteca antes de tentar novamente.",
      );
    } finally {
      dialog.current?.close();
      lock(false);
      api("")
        .then(set)
        .catch(() =>
          warn("Recarregue a biblioteca para conferir o resultado."),
        );
    }
  }
  function card(e: Entry) {
    const link = "#/mesa/" + e.id;
    return (
      <article className="card" key={e.id}>
        <small>
          {e.genre || "Demonstração"}　/　{e.system || "Sistema livre"}
        </small>
        <h3>{e.name}</h3>
        <div className="status">
          {title(e)} ·{" "}
          {e.opened
            ? new Date(e.opened).toLocaleString("pt-BR", {
                dateStyle: "short",
                timeStyle: "short",
              })
            : "Sem data anterior"}
        </div>
        <div className="line">
          <a href={link}>Continuar →</a>
          <a href={link + "/detalhes"}>Detalhes</a>
        </div>
        <div className="manage">
          {!e.demo && (
            <button
              className="reset"
              disabled={busy || !e.started}
              title={
                e.started
                  ? undefined
                  : "Inicie a aventura para poder reiniciar a partida"
              }
              onClick={() => review(e, "reset")}
            >
              Resetar campanha
            </button>
          )}
          <button
            className="reset danger"
            disabled={busy}
            onClick={() => review(e, "delete")}
          >
            Deletar {e.demo ? "demonstração" : "campanha"}
          </button>
        </div>
      </article>
    );
  }
  if (ai) return <Ai back={() => configure(false)} />;
  const active = list?.filter((e) => !e.demo);
  return (
    <main className="library">
      <dialog
        ref={dialog}
        className="management"
        aria-labelledby="management-title"
        onCancel={(e) => {
          if (busy) e.preventDefault();
        }}
        onClose={() => select(undefined)}
      >
        <h2 id="management-title">
          {deleting ? "Deletar definitivamente" : "Resetar campanha"}?
        </h2>
        <strong>{selection?.entry.name}</strong>
        {deleting ? (
          <>
            <p>
              A ficha, o Caderno do Mestre, a partida e todo o histórico desta
              campanha serão apagados definitivamente.
            </p>
            <label>
              Digite o nome completo para confirmar
              <input
                autoComplete="off"
                value={confirmation}
                onChange={(e) => typeName(e.target.value)}
              />
            </label>
          </>
        ) : (
          <p>
            A partida volta ao início, sem turnos, memórias, descobertas e
            progresso de missões. A ficha atual, incluindo o ouro, o Caderno do
            Mestre e as rolagens da ficha ficam salvos. Não é possível desfazer.
          </p>
        )}
        <div className="line">
          <button
            className="reset"
            disabled={busy}
            onClick={() => dialog.current?.close()}
          >
            Cancelar
          </button>
          <button
            className="confirmAction"
            disabled={
              busy || (deleting && confirmation !== selection?.entry.name)
            }
            onClick={manage}
          >
            {busy
              ? "Aguarde…"
              : deleting
                ? "Deletar definitivamente"
                : "Confirmar reset"}
          </button>
        </div>
      </dialog>
      {notice && <p role="status">{notice}</p>}
      <header>
        <b>✧　TAVERNA RPG</b>
        {!wizard && (
          <button
            className="reset"
            disabled={busy}
            onClick={() => configure(true)}
          >
            Inteligência artificial
          </button>
        )}
      </header>
      {wizard ? (
        <Wizard
          edit={edit}
          save={save}
          cancel={() => {
            edit(false);
            start(false);
            warn("");
          }}
          busy={busy}
          error={error}
        />
      ) : (
        <>
          <div className="banner">
            <Coast />
            <div>
              <small>SEU ACERVO</small>
              <h1>Minhas campanhas</h1>
              <button
                disabled={busy || !list}
                onClick={() => {
                  start(true);
                  warn("");
                }}
              >
                Nova campanha
              </button>
            </div>
          </div>
          {error && (
            <p role="alert">
              {error} <button onClick={load}>Recarregar</button>
            </p>
          )}
          {!list && !error && <p>Carregando mesas…</p>}
          {active?.length === 0 && (
            <p>
              Crie sua primeira campanha ou experimente a aventura de
              demonstração abaixo.
            </p>
          )}
          <div className="cards">{active?.map(card)}</div>
          <div className="sectionTitle">
            <h2>Demonstrações</h2>
            <button
              className="reset"
              disabled={busy || !list}
              onClick={() => save()}
            >
              Nova demonstração
            </button>
          </div>
          <p>
            Em <i>A Chave da Taverna</i>, você pode testar o inventário, criar
            uma ficha e investigar a porta do porão.
          </p>
          <div className="cards">{list?.filter((e) => e.demo).map(card)}</div>
        </>
      )}
    </main>
  );
}
