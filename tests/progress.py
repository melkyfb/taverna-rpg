"""Roteiro infantil em simulação isolada."""
import scene as s
from uuid import uuid4
t=s.t
def step(kind,target=None,text=""):
    a=s.body(kind,text)|dict(target=target)
    t.call(s.p,a)
    t.call(s.p,a)
    return s.state()["journal"]
j=s.state()["journal"]
assert len(j["quests"])==1 and j["quests"][0]["state"]=="offered"
assert step("decline",0)["quests"][0]["state"]=="declined"
step("accept",0)
t.call(s.p,s.body("pay")|dict(target=0),409)
if s.state()["place"]!="Praça":
    s.send("act","Caminhar")
s.send("act","Investigar")
s.send("confirm")
s.send("act","Caminhar")
assert step("solve",0,"Levo o sino para a festa")["pending"]
step("approve")
a=s.body("pay")|dict(target=0)
with s.m.ThreadPoolExecutor(2) as pool:
    list(pool.map(lambda _:t.call(s.p,a),range(2)))
assert s.state()["journal"]["gold"]==10
t.call(s.p,s.body("pay")|dict(target=0),409)
for i in range(3):
    assert step("advance",None,"Reúno os amigos e tocamos a melodia")["pending"]
    j=step("approve")
assert j["ending"] and len(j["marks"])==3
t.call(s.p,s.body("act","Observar"),409)
assert s.original==s.m.state()==t.call(s.m.p+"/replay")
print("OK diário, recompensa única, recusa, retomada e final infantil")
