"""Use only with an isolated mock service. Removes its own generated fixture."""
import scene as s
from uuid import uuid4

t, path = s.t, s.m.p
def entry():
    return next(e for e in t.call("/campaigns") if path.endswith(e["id"]))

def manage(action, status=200, snapshot=None):
    e = snapshot or entry()
    return t.call(path + "/manage", dict(action=action, snapshot=e["snapshot"], name=e["name"]), status)

assert s.send("act", "Atravessar correndo")["phase"] == "test"
s.m.send(s.m.cmd("narrative_style", style="balanced"), 409)
s.send("cancel")
s.m.send(s.m.cmd("narrative_style", style="immersive"))
old = entry()
assert old["started"]
original = s.m.state()
before = s.state()
owner = t.owner
t.owner = str(uuid4())
manage("delete", 404, old)
manage("reset", 404, old)
t.owner = owner
manage("delete", 409, old | {"name": "errado"})
s.send("act", "Observo")
manage("reset", 409, old)
manage("reset")
assert s.m.state()["config"]["narrativeStyle"] == "immersive"
assert not entry()["started"]
assert s.state()["phase"] == "idle" and not s.state()["turns"]
assert s.state()["serial"] == before["serial"]
assert original["sheet"] == s.m.state()["sheet"]
assert s.m.state() == t.call(path + "/replay")
assert s.send("open")["phase"] == "ready"
manage("delete", 409, old)
other = t.call("/campaigns", dict(request_id=str(uuid4()),kind="demo"),201)
manage("delete")
t.call(path,status=404)
assert not any(path.endswith(e["id"]) for e in t.call("/campaigns"))
assert t.call("/campaigns/"+other["id"])["id"] == other["id"]
print("OK reset, ficha, caderno, reinício, exclusão, isolamento e conflito")
path = "/campaigns/" + other["id"]
manage("reset", 409)
manage("delete")
t.call(path, status=404)
print("OK exclusão de demonstração")
