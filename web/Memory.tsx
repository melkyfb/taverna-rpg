import { useState, useEffect } from "react";
import { api } from "./api";
import "./memory.css";
type Row = {
  turn: number;
  author: string;
  reason: string;
  place: string;
  text: string;
  indexed: boolean;
};
export function Memory({ id, batch }: { id: string; batch: string }) {
  const [cast, names] = useState<string[]>([]);
  const [serial, revision] = useState<number>();
  const [target, select] = useState(-1);
  const [text, filter] = useState("");
  const [rows, set] = useState<Row[]>();
  const [error, warn] = useState(false);
  useEffect(() => {
    if (target < 0) return;
    let alive = true;
    api("/" + id + "/scene/memory", { batch, target, confirmed: true })
      .then((r) => {
        if (alive) {
          names(r.cast);
          revision(r.serial);
          set(r.rows);
        }
      })
      .catch(() => {
        if (alive) warn(true);
      });
    return () => {
      alive = false;
    };
  }, [target, id, batch]);
  function change(n: number) {
    set(undefined);
    warn(false);
    select(n);
  }
  const matches = rows?.filter((r) =>
    [r.text, r.author, r.place, r.reason]
      .join(" ")
      .toLowerCase()
      .includes(text.trim().toLowerCase()),
  );
  return (
    <div className="memories">
      <button
        aria-expanded={target >= 0}
        onClick={() => {
          change(target < 0 ? 0 : -1);
          filter("");
        }}
      >
        Memória dos personagens
      </button>
      {target >= 0 && (
        <>
          {serial && <small>Revisão da partida · {serial}</small>}
          <label>
            Personagem da memória
            <select
              value={target}
              onChange={(e) => change(Number(e.target.value))}
            >
              {cast.map((p, i) => (
                <option key={i} value={i}>
                  {p}
                </option>
              ))}
            </select>
          </label>
          <label>
            Filtrar lembranças
            <input
              type="search"
              autoComplete="off"
              value={text}
              onChange={(e) => filter(e.target.value)}
            />
          </label>
          <p role="status">
            {error
              ? "Não foi possível consultar esta partida."
              : !rows
                ? "Consultando…"
                : !matches?.length
                  ? "Nenhuma lembrança encontrada."
                  : matches.length +
                    " de " +
                    rows.length +
                    " lembranças · " +
                    rows.filter((r) => r.indexed).length +
                    " com vetor"}
          </p>
          {matches?.map((r, i) => (
            <details key={target + "-" + r.turn + "-" + i}>
              <summary>
                <small>
                  {r.reason} · turno {r.turn}
                </small>
                <span>{r.text}</span>
              </summary>
              <p>
                Origem · {r.place}
                <br />
                Autor · {r.author}
                <br />
                {cast[target]} · {r.reason}
              </p>
            </details>
          ))}
        </>
      )}
    </div>
  );
}
