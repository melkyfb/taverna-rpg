"""Use apenas em instalação descartável em mock."""
import scene as s
from uuid import uuid4

t=s.t
if s.state()["place"]!="Farol":
    s.send("act","Caminhar")
assert s.state()["present"]==dict(id=0,name="Lia")
def tell(n,text):
    a=s.body("talk",text)|dict(target=n)
    t.call(s.p,a)
    t.call(s.p,a)
    return s.state()
def panel(n):
    return t.call(s.p+"/memory",dict(confirmed=True,target=n,batch=s.d.b["batch"]))
secret="Teo guarda a ametista violeta"
t.call(s.p,s.body("talk",secret)|dict(target=1),409)
tell(0,secret)
s.send("act","Caminhar")
assert s.state()["present"]==dict(id=1,name="Teo")
assert secret not in str(panel(1))
assert str(panel(0)).count(secret)==1
assert "Lia" in str(panel(0))
for _ in range(7):
    s.send("act","Observar")
assert secret not in str(panel(1))
tell(1,secret)
assert str(panel(1)).count(secret)==1
assert panel(0)==panel(0)
assert all("messages" not in turn for turn in s.state()["turns"])
assert t.call(s.m.p+"/replay")==s.original
t.call(s.p+"/memory",dict(confirmed=False,target=1,batch=s.d.b["batch"]),403)
t.owner=str(uuid4())
t.call(s.p+"/memory",dict(confirmed=True,target=1,batch=s.d.b["batch"]),404)
print("OK autoria, testemunha, menção, transmissão, reconsulta, isolamento")
