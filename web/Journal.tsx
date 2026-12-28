import { useState } from "react";
import "./journal.css";
type Quest = {
  id: number;
  name: string;
  state: string;
  here: boolean;
  item: string;
  origin: number;
  owner: string;
  receipt?: number;
  reward: number;
  clues: { hint: string; turn: number }[];
};
export type Book = {
  objective: string;
  goal: string;
  day: number;
  gold: number;
  child: boolean;
  marks: { name?: string; status: string; turn: number }[];
  total: number;
  quests: Quest[];
  pending?: { goal: string; kind: string; evidence: string; turn: number };
  recover: boolean;
  armed: boolean;
  failed: boolean;
  ending?: { title: string; text: string };
};
const labels: Record<string, string> = {
  accepted: "Em curso",
  declined: "Recusada",
  offered: "Disponível",
  due: "Recompensa devida",
  paid: "Concluída",
};
export function Journal({
  j,
  send,
  play,
  mock,
}: {
  j: Book;
  play: boolean;
  mock: boolean;
  send: (kind: string, target?: number, solution?: string) => void;
}) {
  const [open, toggle] = useState(false);
  const [decision, ask] = useState("");
  const [solution, write] = useState("");
  const last = j.marks.length + 1 === j.total;
  const pending = j.quests.filter(
    (q) => q.state === "due" || q.state === "accepted",
  );
  const can = play && !j.ending && !j.pending && !j.armed;
  const ends =
    ["quit", "yield", "shelter"].includes(decision) ||
    (decision === "approve" &&
      (j.pending?.kind === "intervene" ||
        (last && j.pending?.kind === "advance"))) ||
    (decision === "skip" && last);
  function act(k: string, id?: number) {
    send(k, id, solution.trim());
  }
  const box = (
    <label>
      Sua intervenção
      <textarea
        rows={3}
        maxLength={2000}
        value={solution}
        placeholder="Descreva como pretende resolver…"
        onChange={(e) => write(e.target.value)}
      />
    </label>
  );
  return (
    <div className="journal">
      <small>
        {j.child ? "Celebração" : "Dia " + j.day} · {j.gold} ouro{" "}
        {mock ? "· Simulação" : ""}
      </small>
      <h3>{j.objective}</h3>
      {j.ending ? (
        <article>
          <small>Epílogo</small>
          <h2>{j.ending.title}</h2>
          <p>{j.ending.text}</p>
          {j.marks.map((m, i) => (
            <p key={i}>
              {m.name || "Marco " + (i + 1)} · {m.status}
            </p>
          ))}
          <p>
            {j.quests.filter((q) => q.receipt).length} recompensas recebidas ·{" "}
            {pending.length} pendências arquivadas
          </p>
        </article>
      ) : (
        <>
          <small>
            Marco {j.marks.length + 1} de {j.total}
          </small>
          <p>{j.goal}</p>
        </>
      )}
      {play && !j.ending && j.pending && (
        <article>
          <small>Turno {j.pending.turn} · resolução proposta</small>
          <h3>{j.pending.goal}</h3>
          <p>{j.pending.evidence}</p>
          <button
            onClick={() =>
              (last && j.pending?.kind === "advance") ||
              j.pending?.kind === "intervene"
                ? ask("approve")
                : send("approve")
            }
          >
            Confirmar resolução
          </button>
          <button className="reset" onClick={() => send("reject")}>
            Manter em aberto
          </button>
        </article>
      )}
      {play && !j.ending && j.armed && !j.pending && (
        <article>
          <h3>A ameaça está prestes a se concretizar</h3>
          {j.failed ? (
            <>
              <p>
                A intervenção falhou. Você ainda pode buscar abrigo, mas a
                ameaça se concretizará.
              </p>
              <button onClick={() => ask("shelter")}>Buscar abrigo</button>
            </>
          ) : (
            <>
              {box}
              <button
                disabled={!solution.trim()}
                onClick={() => act("intervene")}
              >
                Intervir agora
              </button>
            </>
          )}
          <button className="reset" onClick={() => ask("yield")}>
            Deixar acontecer
          </button>
        </article>
      )}
      <button
        className="reset"
        aria-expanded={open}
        onClick={() => toggle(!open)}
      >
        Diário e inventário
      </button>
      {open && (
        <div className="pages">
          {j.marks.map((m, i) => (
            <p key={i}>
              {m.name || "Marco " + (i + 1)} · {m.status} · turno {m.turn}
            </p>
          ))}
          {can && (
            <>
              {j.recover && (
                <p>
                  Os marcos anteriores foram contornados. Recupere uma
                  oportunidade antes de resolver o último objetivo.
                </p>
              )}
              {box}
              <button
                disabled={!solution.trim()}
                onClick={() => act(j.recover ? "recover" : "advance")}
              >
                {j.recover ? "Recuperar oportunidade" : "Avançar objetivo"}
              </button>
              {(j.child || !last) && (
                <button className="reset" onClick={() => ask("skip")}>
                  {j.child ? "Pedir ajuda" : "Contornar marco"}
                </button>
              )}
            </>
          )}
          <h3>Missões e itens</h3>
          {!j.quests.length && (
            <p>Investigue os arredores para descobrir pistas.</p>
          )}
          {j.quests.map((q) => (
            <article key={q.id}>
              <small>
                {labels[q.state]} · {q.reward} ouro
              </small>
              <h3>{q.item}</h3>
              <p>
                {q.owner} · adquirida no turno {q.origin}
              </p>
              {q.clues.map((c) => (
                <p key={c.turn}>
                  Turno {c.turn} · {c.hint}
                </p>
              ))}
              {q.receipt && <p>Recibo · +{q.receipt} ouro</p>}
              {can && (
                <>
                  {["offered", "declined"].includes(q.state) && (
                    <button onClick={() => send("accept", q.id)}>
                      Aceitar missão
                    </button>
                  )}
                  {q.state === "offered" && (
                    <button
                      className="reset"
                      onClick={() => send("decline", q.id)}
                    >
                      Recusar
                    </button>
                  )}
                  {q.state === "accepted" && (
                    <>
                      <p>
                        {q.clues.length}/2 pistas ·{" "}
                        {q.here
                          ? "Responsável presente. Descreva a solução em Sua intervenção acima."
                          : "Procure o responsável."}
                      </p>
                      <button
                        disabled={
                          !q.here || q.clues.length < 2 || !solution.trim()
                        }
                        onClick={() => act("solve", q.id)}
                      >
                        Resolver missão
                      </button>
                    </>
                  )}
                  {q.state === "due" &&
                    (q.here ? (
                      <button onClick={() => send("pay", q.id)}>
                        Receber recompensa
                      </button>
                    ) : (
                      <p>Volte ao responsável para receber.</p>
                    ))}
                </>
              )}
            </article>
          ))}
          {can && (
            <>
              {!j.child && (
                <button className="reset" onClick={() => ask("day")}>
                  Deixar passar um dia
                </button>
              )}
              <button className="reset" onClick={() => ask("quit")}>
                Encerrar aventura
              </button>
            </>
          )}
        </div>
      )}
      {decision && (
        <article role="alert">
          {ends ? (
            <>
              <p>
                A aventura ficará em leitura. Pendências arquivadas não poderão
                ser resolvidas ou cobradas.
              </p>
              {pending.map((q) => (
                <p key={q.id}>
                  {q.name} · {labels[q.state]} · {q.reward} ouro
                </p>
              ))}
            </>
          ) : (
            <p>
              {j.child
                ? "Os amigos ajudarão a concluir esta etapa."
                : decision === "day"
                  ? "Passará um dia e a ameaça avançará um segmento."
                  : "A oportunidade será perdida e a ameaça avançará um segmento."}
            </p>
          )}
          <button
            onClick={() => {
              send(decision);
              ask("");
            }}
          >
            {ends ? "Confirmar encerramento" : "Confirmar decisão"}
          </button>
          <button className="reset" onClick={() => ask("")}>
            Voltar
          </button>
        </article>
      )}
    </div>
  );
}
