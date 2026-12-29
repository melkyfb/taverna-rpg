import { Dossier } from "./Dossier";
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
import { api } from "./api";
import { Library, Details, leave, useDraft } from "./Library";
const store = localStorage;
function Table({
  table,
  details,
  dirty,
  edit,
}: {
  table: string;
  details: boolean;
  dirty: boolean;
  edit: (v: boolean) => void;
}) {
  const [room, set] = useState<Room>();
  const [error, fail] = useState(false);
  const [busy, lock] = useState(true);
  const [tab, go] = useState(details ? "Detalhes" : "Mesa");
  const [pending, resume] = useState<Pending | null>(null);
  const [result, show] = useState<Roll>();
  const [door, investigate] = useState(false);
  const [message, warn] = useState("");
  function open(name: string, scene = false) {
    if (name === tab && (name === "Ficha" || name === "Detalhes")) return;
    if (!leave(dirty)) return;
    edit(false);
    if (location.hash.endsWith("/detalhes") !== (name === "Detalhes")) {
      history.replaceState(
        null,
        "",
        "#/mesa/" + table + (name === "Detalhes" ? "/detalhes" : ""),
      );
    }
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
      edit(false);
      if (response.sheet || response.person) {
        go(response.sheet ? "Mesa" : "Detalhes");
        warn(response.sheet ? "Ficha salva." : "Participante adicionado.");
      } else {
        show(response.faces ? response : undefined);
        go("Dados");
      }
    } catch (e) {
      if (e instanceof Error && ["409", "422", "400"].includes(e.message)) {
        sessionStorage.removeItem(key);
        if (e.message === "409") {
          if (
            dirty &&
            !confirm(
              "Outra ação mudou a mesa. Descartar suas alterações e recarregar?",
            )
          ) {
            warn(
              "Rascunho mantido. Copie suas alterações antes de recarregar.",
            );
            return;
          }
          try {
            edit(false);
            await refresh(path);
            go("Mesa");
            history.replaceState(null, "", "#/mesa/" + table);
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
  async function play(take = false) {
    lock(true);
    fail(false);
    try {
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
        store.removeItem("pending:" + table);
        try {
          await refresh("/" + table);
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
    void api("/" + table + "/open", {}).catch(() => {});
    void play();
  }, []);
  useEffect(() => {
    if (message !== "Ficha salva.") return;
    const timer = window.setTimeout(() => warn(""), 2500);
    return () => window.clearTimeout(timer);
  }, [message]);
  const held = room?.held;
  return (
    <main>
      <header>
        <b>✧　TAVERNA RPG</b>
        <button
          className="reset"
          disabled={busy}
          onClick={() => (location.hash = "")}
        >
          Minhas campanhas
        </button>
      </header>
      {room && !error && (
        <nav>
          {["Mesa", "Ficha", "Dados", "Histórico", "Detalhes"].map((name) => (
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
          onChange={() => {
            if (tab === "Ficha" || tab === "Detalhes") edit(true);
          }}
          disabled={busy}
          key={room.id + room.version}
          className="panel"
        >
          {tab === "Detalhes" ? (
            <Details {...{ room, send, dirty: edit, blocked: !!pending }} />
          ) : tab === "Ficha" ? (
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
      ) : error ? (
        <section>
          <p>Não foi possível abrir esta mesa.</p>
          <button onClick={() => play()}>Tentar novamente</button>
        </section>
      ) : !room ? (
        <p>Abrindo a mesa…</p>
      ) : room.config ? (
        <section className="adventure">
          <small>
            {room.config.genre}　/　{room.config.system}
          </small>
          <h1>{room.config.name}</h1>
          {room.config.premise && <p>{room.config.premise}</p>}
          <div className="line">
            <strong>{room.sheet ? "Ficha pronta" : "Sem ficha"}</strong>
            {!room.sheet && <span>Aventura ainda não preparada</span>}
          </div>
          {pending ? (
            <button onClick={() => open("Dados")}>Retomar teste</button>
          ) : (
            <button
              disabled={busy}
              onClick={() => open(room.sheet ? "Dados" : "Ficha")}
            >
              {room.sheet ? "Abrir dados" : "Criar ficha"}
            </button>
          )}
          {room.sheet && !pending && (
            <Dossier
              key={room.id}
              title={room.config.name}
              id={room.id}
              version={room.version}
              refresh={() => refresh("/" + room.id)}
            />
          )}
        </section>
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
            {held
              ? "Você guarda a chave de ferro. Na haste, três riscos lembram as marcas na porta do porão."
              : "Entre as tábuas do chão, algo brilha à luz da lareira. É uma chave de ferro."}
          </p>
          {pending ? (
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
      </footer>
    </main>
  );
}
function App() {
  const [route, change] = useState(location.hash);
  const [dirty, edit] = useState(false);
  useDraft(dirty);
  useEffect(() => {
    const navigate = (event: HashChangeEvent) => {
      if (!leave(dirty)) {
        history.replaceState(null, "", event.oldURL);
        return;
      }
      edit(false);
      change(location.hash);
      window.scrollTo(0, 0);
    };
    window.addEventListener("hashchange", navigate);
    return () => window.removeEventListener("hashchange", navigate);
  }, [dirty, route]);
  const match = route.match(/^#\/mesa\/([0-9a-f-]{36})(\/detalhes)?$/);
  return match ? (
    <Table
      key={route}
      table={match[1]}
      details={!!match[2]}
      dirty={dirty}
      edit={edit}
    />
  ) : (
    <Library
      edit={edit}
      created={(id) => {
        edit(false);
        const hash = "#/mesa/" + id;
        history.pushState(null, "", hash);
        change(hash);
        window.scrollTo(0, 0);
      }}
    />
  );
}
createRoot(document.getElementById("root")!).render(<App />);
