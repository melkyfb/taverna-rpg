export const styles = {
  immersive: {
    name: "Imersivo",
    example:
      "A chuva tamborila no telhado da estalagem quando a porta se abre e um viajante encharcado entra, apertando uma carta contra o peito.",
  },
  balanced: {
    name: "Equilibrado",
    example:
      "Um viajante encharcado entra na estalagem com uma carta junto ao peito.",
  },
  concise: {
    name: "Conciso",
    example: "Um viajante entra com uma carta.",
  },
};
export type Style = keyof typeof styles;

export function NarrativeStyle({
  value = "immersive",
  disabled,
  onChange,
}: {
  value?: Style;
  disabled: boolean;
  onChange: (style: Style) => void;
}) {
  return (
    <div className="narrativeStyle">
      <label>
        Estilo de narração
        <select
          value={value}
          disabled={disabled}
          onChange={(event) => onChange(event.target.value as Style)}
        >
          {Object.entries(styles).map(([key, style]) => (
            <option key={key} value={key}>
              {style.name}
            </option>
          ))}
        </select>
      </label>
      <p>
        <em>“{styles[value].example}”</em>
      </p>
      <p>
        Só o Mestre com IA em campanhas adultas usa este estilo. Falas rápidas
        continuam breves. Cenas longas podem demorar e custar mais.
      </p>
    </div>
  );
}
