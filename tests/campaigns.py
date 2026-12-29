import check as t
from uuid import uuid4
from concurrent.futures import ThreadPoolExecutor

t.owner=str(uuid4())
assert t.call("/campaigns")==t.call("/campaigns")==[]
meta=dict(name="Mar de Vidro",genre="Fantasia",tone="Aventura",setting="Ilhas",
          premise="O mar parou.",system="2D6",difficulty="normal",audience="infantil",
          participants=[dict(name="Sol",role="player")])
body=dict(kind="campaign",request_id=str(uuid4()),config=meta)
def create(body):
    return t.call("/campaigns",body,201)
with ThreadPoolExecutor(2) as ex:
    a,b=ex.map(create,[body,body])
assert a==b and len(t.call("/campaigns"))==1
assert not a["item"] and not a["held"] and a["history"]==[]
t.call("/campaigns",body|dict(config=meta|dict(name="Outra")),409)
for bad in [dict(name=" "),dict(genre="x"*61),dict(premise="x"*2001),dict(audience=""),dict(system="XXX"),dict(participants=[dict(name="",role="player")])]:
    t.call("/campaigns",body|dict(request_id=str(uuid4()),config=meta|bad),422)
assert "narrativeStyle" not in a["config"]
legacy_owner=t.owner
t.owner=str(uuid4())
styled=create(body|dict(request_id=str(uuid4()),config=meta|dict(narrativeStyle="balanced")))
p="/campaigns/"+styled["id"]
def state():
    return t.call(p)
def cmd(kind,**data):
    return dict(id=str(uuid4()),version=state()["version"],kind=kind,**data)
def send(b,status=200):
    return t.call(p+"/commands",b,status)
assert state()["config"]["narrativeStyle"]=="balanced"
t.call("/campaigns",body|dict(request_id=str(uuid4()),config=meta|dict(narrativeStyle="other")),422)
send(cmd("narrative_style",style="other"),422)
style=cmd("narrative_style",style="concise")
assert send(style)==send(style)==dict(style="concise")
send(style|dict(id=str(uuid4())),409)
assert state()==t.call(p+"/replay")
assert state()["config"]["narrativeStyle"]=="concise"
foreign=cmd("narrative_style",style="immersive")
t.owner=legacy_owner
send(foreign,404)
p="/campaigns/"+a["id"]
assert state()==t.call(p+"/replay")==a
t.call(p+"/actions",dict(request_id=str(uuid4()),expected_version=1,item_id=t.c["item"]),404)
sheet=dict(name="Lua",role="Guia",level=1,hp=10,max=10,gold=0,stats=[0]*4,skills=[],conditions=[],system="2D6")
send(cmd("sheet",sheet=sheet|dict(system="D20",stats=[10]*6)),409)
send(cmd("sheet",sheet=sheet))
assert state()["config"]["participants"][0]["name"]=="Lua"
opts=dict(attr=2,door=True,dc=None,mode=0,reason="",skill=None,conditions=[],bonuses=[0]*5)
send(cmd("prepare",options=opts),422)
r=send(cmd("prepare",options=opts|dict(door=False)))
person=dict(name="Brasa",role="companion")
send(cmd("participant",person=person),409)
send(cmd("narrative_style",style="balanced"),409)
assert "faces" not in str(t.call("/campaigns"))
send(cmd("reveal",roll=r["id"]))
add=cmd("participant",person=person)
assert send(add)==send(add)
assert state()==t.call(p+"/replay") and len(state()["config"]["participants"])==2
version=state()["version"]
t.call(p+"/open",{})
assert state()["version"]==version and t.call("/campaigns")[0]["opened"]
t.owner=str(uuid4())
assert not t.call("/campaigns")
for path in [p,p+"/replay",p+"/pending"]:
    t.call(path,status=404)
t.call(p+"/open",{},404)
send(add,404)
print("OK: biblioteca, entradas, criação concorrente, ficha, participantes, bloqueios e titular")
