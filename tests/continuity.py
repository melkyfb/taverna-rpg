"""Somente em instalação descartável em modo mock."""
from uuid import uuid4
import scene as s
from time import sleep

m, t = s.m, s.t
child_path, child = s.p, s.state()
room = m.create(m.body | dict(request_id=str(uuid4()), config=m.meta | dict(audience="adulto")))
m.p = "/campaigns/" + room["id"]
s.p = p = m.p + "/scene"
m.send(m.cmd("sheet", sheet=m.sheet))
dossier = m.p + "/dossier"
d = t.call(dossier)
assert d["mode"] == "mock"
t.call(dossier, dict(id=str(uuid4()), version=d["version"], revision=d["revision"],
                     action="start", confirmed=True))
for _ in range(100):
    d = t.call(dossier)
    if d["state"] != "running":
        break
    sleep(.05)
assert d["state"] == "preview"
shield = dossier + "/shield"
batch = dict(confirmed=True, batch=d["batch"])
book = t.call(shield, batch)
s.send("open")
t.call(p, s.body("talk", "Olá") | dict(target=0))
assert s.send("act", "Investigar")["phase"] == "confirm"
t.call(p, s.body("introduce", "uma melodia") | dict(target=0), 409)
assert s.send("confirm")["turns"][-1]["clue"]
before = s.state()
label = "uma melodia"
assert label in before["turns"][0]["text"]
a = s.body("introduce", label) | dict(target=0)
owner = t.owner
t.owner = str(uuid4())
t.call(p, a, 404)
t.owner = owner
for change in [dict(target=999), dict(target=None), dict(text="Inventada"),
               dict(version=a["version"]-1), dict(revision=str(uuid4())),
               dict(confirmed=False)]:
    t.call(p, a | change, 409)
for i in [1, 2]:
    t.call(p, a | dict(target=i, text=before["turns"][i]["text"][:6]), 409)


def submit(request):
    try:
        return t.call(p, request)
    except AssertionError as err:
        assert err.args[0][0] == 409, err
        return None


with m.ThreadPoolExecutor(2) as pool:
    pair = [a, a | dict(id=str(uuid4()))]
    replies = list(pool.map(submit, pair))
assert replies.count(None) == 1, replies
winner = pair[1-replies.index(None)]
after = s.state()
assert t.call(p, winner) == after
assert after["seq"] == before["seq"] + 1 and after["phase"] == "ready"
assert after["usage"] == before["usage"] and after["remaining"] == before["remaining"]
assert after["turns"][:-1] == before["turns"]
entry = after["turns"][-1]
assert entry["origin"] == "system" and not entry["recoverable"]
assert entry["before"] == 0 and entry["after"] == [0, 2]
assert after["turns"][0]["recoverable"]
assert not any(x["recoverable"] for x in after["turns"][1:3])
assert after["people"][-1] == dict(id=2, name=label)
t.call(p, s.body("introduce", label) | dict(target=len(before["turns"])), 409)
assert t.call(p, s.body("introduce", label) | dict(target=0))["turns"] == after["turns"]
t.call(p, s.body("talk", "Boa tarde") | dict(target=2))
assert s.state()["turns"][-1]["speaker"] == label
memory = t.call(p+"/memory", dict(confirmed=True, target=2, batch=batch["batch"]))
assert "Olá" not in str(memory) and "Boa tarde" in str(memory)
assert s.send("act", "Caminhar")["place"] != "Farol"
assert not s.state()["turns"][0]["recoverable"]
t.call(p, s.body("introduce", label) | dict(target=0), 409)
assert t.call(p, s.body("travel") | dict(target=0))["people"] == after["people"]
saved = t.call(shield, batch)
assert all(saved[k] == book[k] for k in ("parts", "serial"))
room = next(x for x in t.call("/campaigns") if m.p.endswith(x["id"]))
t.call(m.p+"/manage", dict(action="reset", snapshot=room["snapshot"], name=room["name"]))
assert s.send("open")["people"] == before["people"]
saved = t.call(shield, batch)
assert all(saved[k] == book[k] for k in ("parts", "serial"))
assert child == t.call(child_path)
print("OK recuperação, concorrência, memória, viagem, Caderno e reset")

# A companion added after opening cannot inherit earlier private messages.
t.call(p, s.body("talk", "Conversa anterior") | dict(target=0))
past = s.state()["turns"]
m.send(m.cmd("participant", person=dict(name="Mira", role="companion")))
joined = s.state()
assert joined["turns"] == past
mira, = [person for person in joined["people"] if person["name"] == "Mira"]
assert all(person["name"] != m.sheet["name"] for person in joined["people"])
t.call(p, s.body("talk", "Vamos viajar") | dict(target=mira["id"]))
assert s.state()["turns"][-1]["speaker"] == "Mira"
arrival = s.send("act", "Caminhar")
assert arrival["place"] != joined["place"] and mira in arrival["people"]
assert all(person["id"] != 0 for person in arrival["people"])
memory = t.call(p+"/memory", dict(confirmed=True, target=mira["id"], batch=batch["batch"]))
assert "Vamos viajar" in str(memory) and "Conversa anterior" not in str(memory)
print("OK companheiro, interlocutor, privacidade e viagem")
