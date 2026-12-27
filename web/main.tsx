import { useState, useEffect } from "react";
import { createRoot } from "react-dom/client";
import "./style.css";

import {
  Character,
  Dice,
  History,
  type Room,
  type Pending,
  type Roll,
} from "./Panels";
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
  const [tab, go] = useState("Mesa");
  const [pending, resume] = useState<Pending | null>(null);
  const [result, show] = useState<Roll>();
  const [door, investigate] = useState(false);
  const [message, warn] = useState("");
  function open(name: string, scene = false) {
    investigate(scene);
    go(name);
    show(undefined);
    warn("");
  }
  async function refresh(path: string) {
    const [r, p] = await Promise.all([api(path), api(path + "/pending")]);
    set(r);
    resume(p);
  }
  async function send(data: object) {
    if (!room || busy) return;
    const path = "/" + room.id;
    lock(true);
    warn("");
    const key = "command:" + room.id;
    const command =
      sessionStorage[key] ||
      JSON.stringify({
        ...data,
        id: crypto.randomUUID(),
        version: room.version,
      });
    sessionStorage[key] = command;
    try {
      const response = await api(path + "/commands", JSON.parse(command));
      sessionStorage.removeItem(key);
      await refresh(path);
      if (response.sheet) open("Mesa");
      else {
        show(response.faces ? response : undefined);
        go("Dados");
      }
    } catch (e) {
      if (e instanceof Error && ["409", "422", "400"].includes(e.message)) {
        sessionStorage.removeItem(key);
        if (e.message === "409") {
          try {
            await refresh(path);
            open("Mesa");
          } catch {
            fail(true);
          }
          warn("A mesa mudou. Confira o estado antes de tentar novamente.");
        } else warn("Confira os campos e valores da ficha.");
      } else fail(true);
    } finally {
      lock(false);
    }
  }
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
      await refresh(path);
      if (fresh) open("Mesa");
      if (sessionStorage["command:" + table]) {
        const pendingKey = "command:" + table;
        const response = await api(
          path + "/commands",
          JSON.parse(sessionStorage[pendingKey]),
        ).catch((e) => {
          if (["409", "422", "400"].includes(e.message)) return null;
          throw e;
        });
        sessionStorage.removeItem(pendingKey);
        await refresh(path);
        if (response?.faces) {
          go("Dados");
          show(response);
        }
      }
    } catch (e) {
      if (e instanceof Error && e.message === "409") {
        store.removeItem("pending:" + sessionStorage.table);
        try {
          await refresh("/" + sessionStorage.table);
          warn("Conclua o teste pendente.");
        } catch {
          fail(true);
        }
      } else fail(true);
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
      {room && !error && (
        <nav>
          {["Mesa", "Ficha", "Dados", "Histórico"].map((name) => (
            <button
              aria-current={name === tab ? "page" : undefined}
              key={name}
              disabled={busy}
              onClick={() => open(name)}
            >
              {name}
            </button>
          ))}
        </nav>
      )}
      {message && <p role="alert">{message}</p>}
      {room && !error && tab !== "Mesa" ? (
        <fieldset
          disabled={busy}
          key={room.id + room.version}
          className="panel"
        >
          {tab === "Ficha" ? (
            pending ? (
              <button onClick={() => open("Dados")}>Retomar teste</button>
            ) : (
              <Character room={room} send={send} />
            )
          ) : tab === "Histórico" ? (
            <History room={room} />
          ) : (
            <Dice {...{ room, send, door, pending, api, result }} />
          )}
        </fieldset>
      ) : (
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
          ) : pending ? (
            <button disabled={busy} onClick={() => open("Dados")}>
              Retomar teste
            </button>
          ) : !held ? (
            <button disabled={busy} onClick={() => play(true)}>
              {busy ? "Aguarde…" : "Pegar a chave"}
            </button>
          ) : (
            <strong>✓　Chave recolhida</strong>
          )}
          {!error && room && !pending && (
            <div className="heroActions">
              {!room.sheet ? (
                <button
                  className="reset"
                  disabled={busy}
                  onClick={() => open("Ficha")}
                >
                  Criar ficha
                </button>
              ) : (
                held && (
                  <button disabled={busy} onClick={() => open("Dados", true)}>
                    Investigar a porta
                  </button>
                )
              )}
            </div>
          )}
        </section>
      )}
      {room?.sheet && !error && (
        <aside>
          {room.sheet.name} · {room.sheet.role}　/　HP {room.sheet.hp}/
          {room.sheet.max}　/　{room.sheet.gold} ouro
        </aside>
      )}
      <footer>
        <div>
          <small>INVENTÁRIO</small>
          <div>{room ? (held ? "Chave de ferro" : "Vazio") : "—"}</div>
        </div>
        <button
          className="reset"
          disabled={busy || !!pending}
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
