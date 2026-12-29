const store = localStorage;
const owner = (store.session ||= crypto.randomUUID());
export function api(path: string, body?: object) {
  return request("/api/campaigns" + path, body);
}
export async function request(path: string, body?: object, timeout = 5000) {
  const r = await fetch(path, {
    method: body ? "POST" : "GET",
    headers: { "X-Session": owner, "Content-Type": "application/json" },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(timeout),
  });
  if (!r.ok) throw Error(String(r.status));
  return r.json();
}

export function saveNarrativeStyle(
  campaign: string,
  version: number,
  style: import("./NarrativeStyle").Style,
) {
  return api("/" + campaign + "/commands", {
    id: crypto.randomUUID(),
    kind: "narrative_style",
    version,
    style,
  });
}
