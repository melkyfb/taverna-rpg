"""Run against a local server. Each run creates isolated synthetic campaigns."""
import check as t
from uuid import uuid4
from concurrent.futures import ThreadPoolExecutor

p=t.p
def current():
    return t.call(p)

def command(kind, **data):
    return dict(id=str(uuid4()),version=current()["version"],kind=kind,**data)

def send(cmd,status=200):
    return t.call(p+"/commands",cmd,status)

sheet=dict(name="Lia",role="Batedora",system="D20",level=1,hp=10,max=10,gold=0,
           stats=[9,12,10,10,10,10],skills=["Leitura"],conditions=[dict(name="Dor",value=-3)])
for sides in (4,6,8,10,12,20,100):
    cmd=command("quick",sides=sides)
    r=send(cmd)
    assert 1<=r["total"]<=sides and send(cmd)==r
    send(dict(cmd,sides=7),409)
for bad in [dict(hp=11),dict(stats=[0]*6),dict(gold=-1),dict(level=0)]:
    send(command("sheet",sheet=sheet|bad),422)
send(command("sheet",sheet=sheet))
opts=dict(attr=3,door=True,dc=9,mode=-1,reason="Escuro",skill=0,conditions=[0],bonuses=[10]*5)
def prepare():
    pre=t.call(p+"/preview",dict(version=current()["version"],options=opts))
    cmd=command("prepare",options=opts)
    public=send(cmd)
    assert public["plan"]==pre and public==send(cmd)
    assert t.call(p+"/pending")==public
    assert all(k not in public["plan"] for k in ("faces","total","outcome","story"))
    return public

send(command("prepare",options=opts,faces=[20]),422)
send(command("prepare",options=opts|dict(conditions=[0,0])),422)
frozen=prepare()
assert frozen["plan"]["mode"]==0 and frozen["plan"]["modifier"]==8
assert not any(x.get("story") for x in current()["history"])
send(command("quick",sides=4),409)
send(command("sheet",sheet=sheet),409)
session=t.owner
t.owner=str(uuid4())
t.call(p+"/pending",status=404)
t.owner=session
cmd=command("reveal",roll=frozen["id"])
with ThreadPoolExecutor(2) as ex:
    a,b=ex.map(send,[cmd,cmd])
assert a==b and a["story"] and a["faces"]
send(command("sheet",sheet=sheet|dict(stats=[12]*6,hp=6)))
assert current()["held"] and current()["history"][-2]==a
assert current()==t.call(p+"/replay")
story=sheet|dict(system="2D6",stats=[0,-1,1,3])
send(command("sheet",sheet=story),409)
p,_=t.create()
send(command("sheet",sheet=story))
opts=dict(attr=2,door=True,dc=None,mode=0,reason="",skill=None,conditions=[],bonuses=[0]*5)
r=prepare()
assert sum(r["plan"]["counts"])==36
res=send(command("reveal",roll=r["id"]))
assert len(res["faces"])==2 and sum(res["faces"])+1==res["total"]
assert current()==t.call(p+"/replay")
print("OK: ficha, sete dados, opções, limites, segredo, revelação, replay e 2D6")

# Odds and the selected face agree across all three D20 modes.
p,_=t.create()
send(command("sheet",sheet=sheet))
for mode,chance in ((0,6000),(1,8400),(-1,3600)):
    opts=dict(attr=3,door=False,dc=9,mode=mode,reason="Teste",skill=None,conditions=[],bonuses=[0]*5)
    r=prepare()
    assert r["plan"]["chance"]==chance
    res=send(command("reveal",roll=r["id"]))
    faces=res["faces"]
    assert len(faces)==1+abs(mode)
    assert faces[res["chosen"]]==(max(faces) if mode>=0 else min(faces))
    assert "story" not in res
print("OK: modos, chances e descarte D20")
