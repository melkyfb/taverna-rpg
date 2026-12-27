import { useState, useEffect } from "react";
import { createRoot } from "react-dom/client";
import "./style.css";

type Room = { id: string; item: string; version: number; held: boolean };
const store = localStorage;
const owner = (store.session ||= crypto.randomUUID());
async function api(path: string, body?: object) {
  const r = await fetch("/api/campaigns" + path, {
    method: body ? "POST" : "GET",
    headers: { "X-Session": owner, "Content-Type": "application/json" },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(5000),
  });
  if (!r.ok) throw Error(String(r.status));
  return r.json();
}
function Table() {
  const [room, set] = useState<Room>();
  const [error, fail] = useState(false);
  const [busy, lock] = useState(true);
  async function play(take = false, fresh = false) {
    lock(true);
    fail(false);
    try {
      if (fresh || !(sessionStorage.table || store.table)) {
        const created = await api("", {});
        sessionStorage.table = store.table = created.id;
      }
      const table = (sessionStorage.table ||= store.table);
      const path = "/" + table;
      const key = "pending:" + table;
      if (take && room && !store[key])
        store[key] = JSON.stringify({
          request_id: crypto.randomUUID(),
          expected_version: room.version,
          item_id: room.item,
        });
      if (store[key]) {
        const a = JSON.parse(store[key]);
        let r = await api(path + "/actions", a);
        for (let n = 0; n < 60 && r.status === "pending"; n++) {
          await new Promise((done) => setTimeout(done, 200));
          r = await api(path + "/requests/" + a.request_id);
        }
        if (r.status === "pending") throw Error("timeout");
        store.removeItem(key);
      }
      set(await api(path));
    } catch {
      fail(true);
    } finally {
      lock(false);
    }
  }
  useEffect(() => {
    void play();
  }, []);
  const held = room?.held;
  return (
    <main>
      <header>
        <b>✧　TAVERNA RPG</b>
        <small>MESA SOLO</small>
      </header>
      <section>
        <div className="art">
          <svg viewBox="0 0 240 170" aria-hidden="true">
            <g fill="none" stroke="currentColor">
              <circle cx="120" cy="85" r="78" opacity=".32" />
              <path d="M120 2L203 85 120 168 37 85Z" opacity=".5" />
              <g transform="rotate(-36 120 85)" strokeWidth="7">
                <circle cx="68" cy="85" r="23" />
                <path d="M91 85H194M181 85V107M161 85V99M106 76V94" />
              </g>
              <path d="M61 38v24M49 50h24M174 104v30M159 119h30" />
            </g>
          </svg>
        </div>
        <small>CAPÍTULO I　 /　 SALÃO PRINCIPAL</small>
        <h1>A Chave da Taverna</h1>
        <p aria-live="polite">
          {error
            ? "A mesa não respondeu. Tente retomar a jogada."
            : !room
              ? "Abrindo a mesa…"
              : held
                ? "Você guarda a chave de ferro. Na haste, três riscos lembram as marcas na porta do porão."
                : "Entre as tábuas do chão, algo brilha à luz da lareira. É uma chave de ferro."}
        </p>
        {error ? (
          <button onClick={() => play()}>Retomar jogada</button>
        ) : !held ? (
          <button disabled={busy} onClick={() => play(true)}>
            {busy ? "Aguarde…" : "Pegar a chave"}
          </button>
        ) : (
          <strong>✓　Chave recolhida</strong>
        )}
      </section>
      <footer>
        <div>
          <small>INVENTÁRIO</small>
          <div>{room ? (held ? "Chave de ferro" : "Vazio") : "—"}</div>
        </div>
        <button
          className="reset"
          disabled={busy}
          onClick={() => {
            if (
              confirm(
                "Iniciar outra mesa? A mesa atual ficará salva no banco, sem acesso pelo menu.",
              )
            )
              play(false, true);
          }}
        >
          Nova mesa
        </button>
      </footer>
    </main>
  );
}
createRoot(document.getElementById("root")!).render(<Table />);
