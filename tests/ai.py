"""Smoke test. Refuses to send diagnostics unless the server is in mock mode."""
import json
import os
import urllib.request
from urllib.error import HTTPError
from uuid import uuid4

url = os.getenv("URL", "http://127.0.0.1:8080") + "/api/ai"
session = str(uuid4())


def call(path="", body=None, status=200, who=session):
    req = urllib.request.Request(url + path, json.dumps(body).encode() if body else None,
                                 {"Content-Type": "application/json", "X-Session": who})
    try:
        r = urllib.request.urlopen(req, timeout=5)
    except HTTPError as err:
        r = err
    assert r.status == status, (r.status, status)
    return json.load(r) if status == 200 else None


panel = call()
if panel["mode"] != "mock":
    raise SystemExit("Use AI_MODE=mock para rodar este teste.")
assert panel["today"] == [] and panel["last"] is None
for op in ("connect", "generate"):
    cmd = dict(id=str(uuid4()), operation=op, role="gm", revision=panel["revision"])
    call("/tests", cmd | dict(prompt="não enviar"), 422)
    call("/tests", cmd | dict(revision=str(uuid4())), 409)
    r = call("/tests", cmd)
    assert r["status"] == "ok" and r["mode"] == "mock"
    if op == "generate":
        assert r.pop("text")
    assert call("/tests", cmd) == r == call("/tests/" + cmd["id"])
    call("/tests", cmd | dict(role="npc"), 409)
    call("/tests/" + cmd["id"], status=404, who=str(uuid4()))
assert call()["remaining"] == panel["remaining"]
assert len(call()["today"]) == 2
assert call(who=str(uuid4()))["today"] == []
print("OK: mock, painel, idempotência, revisão, isolamento e cota")
