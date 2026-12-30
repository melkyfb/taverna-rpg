"""Integração local, somente mock."""
import dossier as d
from uuid import uuid4
from time import sleep
m=d.m
t=d.t
p=m.p+"/scene"
t.call(p,status=404)
t.owner=d.previous
original=m.state()
def state():
    for _ in range(150):
        s=t.call(p)
        if s["phase"]!="running":
            return s
        sleep(.03)
    raise AssertionError("timeout")
def body(kind,text=""):
    s=state()
    return dict(id=str(uuid4()),revision=s["revision"],version=s["version"],
                seq=s["seq"],confirmed=True,kind=kind,text=text)
def send(kind,text=""):
    a=body(kind,text)
    t.call(p,a)
    return state()
assert state()["phase"]=="idle"
assert state()["groupCap"] == 4 and state()["groupAvailable"] is False
a=body("open")
for invalid in (0,5):
    t.call(p,a|dict(groupLimit=invalid),409)
assert state()["seq"] == a["seq"]
t.call(p,a|dict(confirmed=False),409)
with m.ThreadPoolExecutor(2) as pool:
    list(pool.map(lambda _:t.call(p,a),range(2)))
assert len(state()["turns"])==1
seq = state()["seq"]
t.call(p,a)
t.call(p,a|dict(groupLimit=2),409)
assert state()["seq"] == seq
t.call(p,a|dict(id=str(uuid4())),409)
t.call(p,body("talk","Olá")|dict(target=0))
assert state()["turns"][-1]["speaker"]=="Lia"
assert send("act","Investigar")["phase"]=="confirm"
assert send("confirm")["turns"][-1]["clue"]
assert send("act","Atravessar correndo")["phase"]=="test"
m.send(m.cmd("sheet",sheet=m.sheet),409)
assert send("cancel")["phase"]=="ready"
assert send("act","Atravessar correndo")["phase"]=="test"
assert send("roll")["phase"]=="hidden"
assert "faces" not in str(state())
r=body("reveal")
t.call(p,r)
s=state()
assert s["turns"][-1]["roll"]["faces"]
t.call(p,r)
assert state()==s
assert send("act","Caminhar")["place"]!=s["place"]
assert original==m.state()==t.call(m.p+"/replay")
print("OK cena, diálogo, pistas, movimento, rolagem, retomada, isolamento")

if __name__ == "__main__":
    before = state()
    travel = body("travel") | dict(target=s["world"]["at"])
    arrived = t.call(p, travel)
    assert arrived["phase"] == "ready" and arrived["place"] == s["place"]
    assert arrived["seq"] == before["seq"] + 1
    assert arrived["usage"] == before["usage"]
    assert arrived["canDescribe"] is False  # Simulação não oferece IA.
    t.call(p, travel)
    t.call(p, body("describe"), 409)
    assert state() == arrived
