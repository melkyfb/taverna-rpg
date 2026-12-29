import { useState } from "react";
import "./recover-person.css";

function key(value: string) {
  return value.trim().replace(/\s+/g, " ").toLowerCase();
}

export function RecoverPerson({
  text,
  busy,
  onConfirm,
  people = [],
}: {
  text: string;
  busy: boolean;
  onConfirm: (label: string) => void;
  people?: { name: string }[];
}) {
  const [draft, edit] = useState<string>();
  if (draft === undefined)
    return (
      <button className="reset" disabled={busy} onClick={() => edit("")}>
        Recuperar personagem
      </button>
    );

  const label = draft.trim();
  const existing = people.find((p) => key(p.name) === key(label));
  const valid =
    [...label].length >= 2 &&
    [...label].length <= 60 &&
    /\p{L}/u.test(label) &&
    !/\p{Cc}/u.test(label) &&
    text.includes(label);

  return (
    <fieldset className="recoverPerson" disabled={busy}>
      <legend>Recuperar personagem</legend>
      <label>
        Narração do Mestre
        <textarea
          readOnly
          rows={4}
          value={text}
          ref={(t) => {
            if (!t) return;
            const select = () => {
              if (t.selectionStart !== t.selectionEnd)
                edit(t.value.slice(t.selectionStart, t.selectionEnd));
            };
            t.addEventListener("select", select);
            return () => t.removeEventListener("select", select);
          }}
        />
      </label>
      <label>
        Trecho da narração
        <input value={draft} onChange={(e) => edit(e.target.value)} />
      </label>
      <p aria-live="polite">
        {existing
          ? "Já está em cena. Use Falar com " + existing.name + "."
          : valid
            ? "Entrará em cena sem enviar mensagem: " + label
            : "Selecione ou digite um nome ou descrição de alguém presente, exatamente como aparece acima (2 a 60 caracteres)."}
      </p>
      <div className="choices">
        <button className="reset" onClick={() => edit(undefined)}>
          Cancelar
        </button>
        <button disabled={!valid || !!existing} onClick={() => onConfirm(label)}>
          Adicionar à cena
        </button>
      </div>
    </fieldset>
  );
}
