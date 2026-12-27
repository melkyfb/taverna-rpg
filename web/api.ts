const store = localStorage;
const owner = (store.session ||= crypto.randomUUID());
export async function api(path: string, body?: object) {
  const r = await fetch("/api/campaigns" + path, {
    method: body ? "POST" : "GET",
    headers: { "X-Session": owner, "Content-Type": "application/json" },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(5000),
  });
  if (!r.ok) throw Error(String(r.status));
  return r.json();
}
