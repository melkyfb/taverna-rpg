"""Use somente na instalação de teste em modo mock."""
import campaigns as m
import time
from uuid import uuid4

t=m.t
t.owner=str(uuid4())
room=m.create(m.body|dict(request_id=str(uuid4())))
m.p="/campaigns/"+room["id"]
p=m.p+"/dossier"
t.call(p,status=409)
m.send(m.cmd("sheet",sheet=m.sheet))
s=t.call(p)
assert s["state"]=="idle" and s["mode"]=="mock"
a=dict(id=str(uuid4()),version=s["version"],revision=s["revision"],action="start",confirmed=True)
t.call(p,a|dict(confirmed=False),409)
with m.ThreadPoolExecutor(2) as pool:
    list(pool.map(lambda _:t.call(p,a),range(2)))
for _ in range(100):
    s=t.call(p)
    if s["state"]!="running":
        break
    time.sleep(.05)
assert s["state"]=="preview" and s["done"]==6,s
t.call(p,a|dict(id=str(uuid4())),409)
q=p+"/shield"
t.call(q,dict(confirmed=False,batch=s["batch"]),403)
b=dict(confirmed=True,batch=s["batch"])
t.call(q,b|dict(batch=str(uuid4())),409)
doc=t.call(q,b)
assert len(doc["parts"][2])==1 and len(doc["parts"][3])==2
edit=b|dict(serial=doc["serial"],changes=doc["parts"][1:4])
edit["changes"][1][0]["gold"]=-1
t.call(q,edit,422)
edit["changes"][1][0]["gold"]=10
assert t.call(q,edit)["serial"]==2
t.call(q,edit,409)
assert m.state()==t.call(m.p+"/replay")
assert "Farol" not in str([m.state(),s,t.call("/campaigns"),t.call("/ai")])
previous=t.owner
t.owner=str(uuid4())
t.call(p,status=404)
t.call(q,b,404)
print("OK dossiê, simulação, escudo e revisões")
