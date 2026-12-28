import { SceneTurn } from "./Scene";
import { useEffect, useState } from "react";

const classic = [
  "Força",
  "Destreza",
  "Constituição",
  "Inteligência",
  "Sabedoria",
  "Carisma",
];
const story = ["Corpo", "Agilidade", "Mente", "Espírito"];
const categories = [
  "Reputação",
  "Preparação",
  "Posição",
  "Equipamento",
  "Estado",
  "Ajuda",
  "Conhecimento",
];
const modeName = ["Desvantagem", "Normal", "Vantagem"];
type Sheet = {
  name: string;
  role: string;
  system: string;
  level: number;
  hp: number;
  max: number;
  gold: number;
  stats: number[];
  skills: string[];
  conditions: { name: string; value: number }[];
};
type Options = {
  attr: number;
  door: boolean;
  dc: number | null;
  mode: number;
  reason: string;
  skill: number | null;
  conditions: number[];
  bonuses: number[];
};
export type Plan = {
  system: string;
  attribute: string;
  modifier: number;
  input: Options;
  mode: number;
  counts: number[];
  chance: number;
  skill?: string;
  effects?: Sheet["conditions"];
  parts?: {
    base: number;
    bonus: number;
    raw: number[];
    applied: number[];
    excess: number;
  };
};
export type Pending = { id: string; plan: Plan };
export type Roll = Plan & {
  id: string;
  faces: number[];
  chosen?: number;
  sides?: number;
  total: number;
  story?: string;
  outcome?: string;
};
export type Room = {
  id: string;
  item: string | null;
  config: import("./Library").Config | null;
  version: number;
  held: boolean;
  sheet: Sheet | null;
  history: (
    | { sheet: Sheet }
    | { sealed: true }
    | { scene: import("./Scene").Turn }
    | Roll
  )[];
};
type Command = (data: object) => void;
function empty(system = "D20"): Sheet {
  return {
    system,
    name: "",
    role: "",
    level: 1,
    hp: 10,
    max: 10,
    gold: 0,
    stats: system === "D20" ? Array(6).fill(10) : [0, 0, 0, 0],
    skills: [],
    conditions: [],
  };
}
const signed = (n: number) => (n >= 0 ? "+" + n : String(n));
function num(
  label: string,
  value: number,
  set: (n: number) => void,
  min: number,
  max: number,
  key = label,
) {
  return (
    <label key={key}>
      {label}
      <input
        required
        type="number"
        value={Number.isNaN(value) ? "" : value}
        min={min}
        max={max}
        onChange={(e) => set(e.target.valueAsNumber)}
      />
    </label>
  );
}
function update<T>(a: T[], i: number, v: T) {
  return a.map((x, j) => (i === j ? v : x));
}
const conditions = (s: Sheet) =>
  s.conditions
    .map((c) => c.name + (s.system === "D20" ? " " + signed(c.value) : ""))
    .join(", ") || "nenhuma";

export function Character({ room, send }: { room: Room; send: Command }) {
  const old = room.sheet;
  const [s, set] = useState(
    old || {
      ...empty(room.config?.system),
      name:
        room.config?.participants.find((p) => p.role === "player")?.name || "",
    },
  );
  const d = s.system === "D20";
  function save() {
    const changes = old
      ? [
          s.hp !== old.hp || s.max !== old.max
            ? "HP " + old.hp + "/" + old.max + " → " + s.hp + "/" + s.max
            : "",
          s.gold !== old.gold ? "Ouro " + old.gold + " → " + s.gold : "",
          conditions(old) !== conditions(s)
            ? "Condições: " + conditions(old) + " → " + conditions(s)
            : "",
        ].filter(Boolean)
      : [];
    if (
      !changes.length ||
      confirm("Confirmar alterações?\n" + changes.join("\n"))
    )
      send({ kind: "sheet", sheet: s });
  }
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        save();
      }}
    >
      <small>PERSONAGEM　/　{s.system}</small>
      <h2>{old ? old.name : "Criar personagem"}</h2>
      {!old && !room.config && (
        <>
          <div className="line">
            {["D20", "2D6"].map((system) => (
              <button
                type="button"
                key={system}
                aria-pressed={s.system === system}
                onClick={() => {
                  if (system !== s.system)
                    set({ ...s, system, stats: empty(system).stats });
                }}
              >
                {system === "D20" ? "Clássico D20" : "Narrativo 2D6"}
              </button>
            ))}
          </div>
          <p>O sistema fica definido ao criar a ficha.</p>
        </>
      )}
      <div className="grid two">
        <label>
          Nome
          <input
            required
            maxLength={80}
            value={s.name}
            onChange={(e) => set({ ...s, name: e.target.value })}
          />
        </label>
        <label>
          Classe ou papel
          <input
            required
            maxLength={80}
            value={s.role}
            onChange={(e) => set({ ...s, role: e.target.value })}
          />
        </label>
      </div>
      <div className="grid">
        {num("Nível", s.level, (level) => set({ ...s, level }), 1, 65535)}
        {num("HP atual", s.hp, (hp) => set({ ...s, hp }), 0, s.max)}
        {num("HP máximo", s.max, (max) => set({ ...s, max }), 1, 65535)}
        {num("Ouro", s.gold, (gold) => set({ ...s, gold }), 0, 4294967295)}
      </div>
      <h3>Atributos</h3>
      <div className="grid stats">
        {(d ? classic : story).map((name, i) =>
          num(
            name +
              (d && Number.isFinite(s.stats[i])
                ? "  (" + signed(Math.floor((s.stats[i] - 10) / 2)) + ")"
                : ""),
            s.stats[i],
            (n) => set({ ...s, stats: update(s.stats, i, n) }),
            d ? 1 : -2,
            d ? 20 : 3,
            name,
          ),
        )}
      </div>
      <h3>Habilidades</h3>
      {s.skills.map((name, i) => (
        <div className="line" key={i}>
          <input
            aria-label={"Habilidade " + (i + 1)}
            maxLength={80}
            required
            value={name}
            onChange={(e) =>
              set({ ...s, skills: update(s.skills, i, e.target.value) })
            }
          />
          <button
            type="button"
            className="reset"
            onClick={() =>
              set({ ...s, skills: s.skills.filter((_, j) => i !== j) })
            }
          >
            Remover
          </button>
        </div>
      ))}
      <button
        className="reset"
        type="button"
        disabled={s.skills.length >= 20}
        onClick={() => set({ ...s, skills: [...s.skills, ""] })}
      >
        + Habilidade
      </button>
      <h3>Condições</h3>
      {s.conditions.map((c, i) => (
        <div className="line" key={i}>
          <label>
            Condição
            <input
              required
              maxLength={80}
              value={c.name}
              onChange={(e) =>
                set({
                  ...s,
                  conditions: update(s.conditions, i, {
                    ...c,
                    name: e.target.value,
                  }),
                })
              }
            />
          </label>
          {d &&
            num(
              "Ajuste",
              c.value,
              (value) =>
                set({
                  ...s,
                  conditions: update(s.conditions, i, { ...c, value }),
                }),
              -5,
              5,
            )}
          <button
            className="reset"
            type="button"
            onClick={() =>
              set({ ...s, conditions: s.conditions.filter((_, j) => i !== j) })
            }
          >
            Remover
          </button>
        </div>
      ))}
      <button
        type="button"
        className="reset"
        disabled={s.conditions.length >= 20}
        onClick={() =>
          set({ ...s, conditions: [...s.conditions, { name: "", value: 0 }] })
        }
      >
        + Condição
      </button>
      <p>Inventário · {room.held ? "Chave de ferro" : "Vazio"}</p>
      <button>{old ? "Salvar alterações" : "Criar ficha"}</button>
    </form>
  );
}
export function Formula({ plan: p }: { plan: Plan }) {
  const need = Math.max(2, Math.min(20, (p.input.dc || 0) - p.modifier));
  return (
    <div className="formula">
      <b>
        {p.attribute} · {p.system} {signed(p.modifier)}
      </b>
      {p.counts ? (
        <p>
          {["Falha", "Custo", "Sucesso"]
            .map(
              (s, i) => s + " " + ((p.counts[i] * 100) / 36).toFixed(1) + "%",
            )
            .join(" · ")}
        </p>
      ) : (
        <>
          <p>
            {modeName[p.mode + 1]} · CD {p.input.dc} · precisa {need}+ ·{" "}
            {p.chance / 100}% de sucesso
          </p>
          <details>
            <summary>Detalhar modificadores</summary>
            <p>
              Atributo {signed(p.parts!.base)} · Situação{" "}
              {signed(p.parts!.bonus)} · Excedente {signed(p.parts!.excess)}
            </p>
            {categories.map((name, i) => (
              <div key={name}>
                {name} {signed(p.parts!.raw[i])} → {signed(p.parts!.applied[i])}
              </div>
            ))}
            <p>
              {[
                p.skill,
                p.input.reason,
                ...(p.effects || []).map((c) => c.name + " " + signed(c.value)),
              ]
                .filter(Boolean)
                .join(" · ")}
            </p>
          </details>
        </>
      )}
    </div>
  );
}
export function Result({ roll: r }: { roll: Roll }) {
  return (
    <article className="result">
      {r.sides ? <b>Avulsa · D{r.sides}</b> : <Formula plan={r} />}
      <div className="line">
        {r.faces.map((f, i) =>
          r.chosen != null && r.chosen !== i ? (
            <del key={i} aria-label={"Descartado " + f}>
              {f}
            </del>
          ) : (
            <strong key={i}>{f}</strong>
          ),
        )}
        <em>
          Total {r.total}　{r.outcome}
        </em>
      </div>
      {r.story && <p>{r.story}</p>}
    </article>
  );
}
export function History({ room }: { room: Room }) {
  return (
    <>
      <h2>Histórico</h2>
      {!room.history.length && (
        <p>Aqui aparecerão as fichas e rolagens desta mesa.</p>
      )}
      {[...room.history].reverse().map((h, i) =>
        "scene" in h ? (
          <SceneTurn key={i} turn={h.scene} />
        ) : "sealed" in h ? (
          <p key={i}>Aventura preparada pelo Mestre</p>
        ) : "sheet" in h ? (
          <article key={i}>
            <b>
              {h.sheet.name} ·{" "}
              {i === room.history.length - 1 ? "Ficha" : "Ficha salva"}
            </b>
            <p>
              {h.sheet.role} · Nível {h.sheet.level} · HP {h.sheet.hp}/
              {h.sheet.max} · Ouro {h.sheet.gold}
              <br />
              Condições: {conditions(h.sheet)}
            </p>
          </article>
        ) : (
          <Result key={h.id} roll={h} />
        ),
      )}
    </>
  );
}
function TestForm({
  s,
  door,
  send,
  api,
  room,
}: {
  s: Sheet;
  door: boolean;
  send: Command;
  api: (p: string, b: object) => Promise<Plan>;
  room: Room;
}) {
  const d = s.system === "D20";
  const [o, set] = useState<Options>({
    attr: door ? (d ? 3 : 2) : 0,
    door,
    dc: d ? 10 : null,
    mode: 0,
    reason: "",
    skill: null,
    conditions: [],
    bonuses: [0, 0, 0, 0, 0],
  });
  const [preview, show] = useState<{ o: Options; plan?: Plan }>();
  useEffect(() => {
    let live = true;
    const timer = setTimeout(
      () =>
        api("/" + room.id + "/preview", { options: o, version: room.version })
          .then((plan) => {
            if (live) show({ o, plan });
          })
          .catch(() => {
            if (live) show({ o });
          }),
      140,
    );
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [o, room.version, room.id, api]);
  const plan = preview?.o === o ? preview.plan : undefined;
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        if (plan) send({ kind: "prepare", options: o });
      }}
    >
      <h2>{door ? "Os riscos na porta" : "Teste de atributo"}</h2>
      <div className="grid two">
        <label>
          Atributo
          <select
            disabled={door}
            value={o.attr}
            onChange={(e) => set({ ...o, attr: +e.target.value })}
          >
            {(d ? classic : story).map((name, i) => (
              <option value={i} key={name}>
                {name}
              </option>
            ))}
          </select>
        </label>
        {d && num("Dificuldade", o.dc!, (dc) => set({ ...o, dc }), 1, 30)}
      </div>
      {d && (
        <>
          <div className="grid two">
            <label>
              Circunstância
              <select
                value={o.mode}
                onChange={(e) =>
                  set({ ...o, mode: +e.target.value, reason: "" })
                }
              >
                {modeName.map((n, i) => (
                  <option key={n} value={i - 1}>
                    {n}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Habilidade aplicável
              <select
                value={o.skill ?? -1}
                onChange={(e) =>
                  set({
                    ...o,
                    skill: +e.target.value === -1 ? null : +e.target.value,
                  })
                }
              >
                <option value={-1}>Nenhuma</option>
                {s.skills.map((n, i) => (
                  <option key={i} value={i}>
                    {n}
                  </option>
                ))}
              </select>
            </label>
          </div>
          {o.mode !== 0 && (
            <label>
              Motivo da vantagem ou desvantagem
              <input
                required
                maxLength={100}
                value={o.reason}
                onChange={(e) => set({ ...o, reason: e.target.value })}
              />
            </label>
          )}
          {s.conditions.map((c, i) => (
            <label className="line" key={i}>
              <input
                type="checkbox"
                checked={o.conditions.includes(i)}
                onChange={(e) =>
                  set({
                    ...o,
                    conditions: e.target.checked
                      ? [...o.conditions, i]
                      : o.conditions.filter((j) => j !== i),
                  })
                }
              />
              {c.name} {signed(c.value)}
            </label>
          ))}
          <details>
            <summary>Ajustes da cena</summary>
            <div className="grid">
              {[0, 1, 2, 5, 6].map((j, i) =>
                num(
                  categories[j],
                  o.bonuses[i],
                  (v) => set({ ...o, bonuses: update(o.bonuses, i, v) }),
                  -100,
                  100,
                ),
              )}
            </div>
          </details>
        </>
      )}
      {plan ? (
        <Formula plan={plan} />
      ) : (
        <p>
          {preview?.o === o
            ? "Confira os campos ou recarregue a mesa."
            : "Calculando chances…"}
        </p>
      )}
      <button disabled={!plan}>Preparar teste</button>
    </form>
  );
}
export function Dice({
  room,
  pending,
  door,
  send,
  api,
  result,
}: {
  room: Room;
  pending: Pending | null;
  door: boolean;
  send: Command;
  api: (p: string, b: object) => Promise<Plan>;
  result?: Roll;
}) {
  if (pending)
    return (
      <>
        <small>TESTE PREPARADO</small>
        <h2>
          {pending.plan.input.door ? "Os riscos na porta" : "Rolagem pendente"}
        </h2>
        <Formula plan={pending.plan} />
        <button onClick={() => send({ kind: "reveal", roll: pending.id })}>
          Rolar
        </button>
      </>
    );
  return (
    <>
      {result && <Result roll={result} />}
      {room.sheet ? (
        <TestForm
          key={String(door)}
          s={room.sheet}
          {...{ room, door, send, api }}
        />
      ) : (
        <p>Crie uma ficha para fazer testes de atributo.</p>
      )}
      <h3>Rolagem rápida</h3>
      <div className="line">
        {[4, 6, 8, 10, 12, 20, 100].map((sides) => (
          <button
            className="reset"
            key={sides}
            onClick={() => send({ kind: "quick", sides })}
          >
            D{sides}
          </button>
        ))}
      </div>
    </>
  );
}
