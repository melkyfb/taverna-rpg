"""Mundo dinâmico em instalação descartável com AI_MODE=mock."""
import scene as s


def step(kind, target=None, text=""):
    request = s.body(kind, text) | dict(target=target)
    s.t.call(s.p, request)
    after = s.state()
    s.t.call(s.p, request)
    assert s.state() == after
    return after


def memory(target):
    return str(s.t.call(s.p + "/memory", dict(
        confirmed=True, target=target, batch=s.d.b["batch"]
    )))


def investigate():
    assert step("act", text="Investigar")["phase"] == "confirm"
    return step("confirm")["journal"]


# scene.py já recolheu a pista original do Farol.
if s.state()["place"] != "Farol":
    s.send("act", "Caminhar")
origin = s.state()["world"]["at"]
search = "Procuro uma padaria para trabalhar"
found = step("act", text=search)
world = found["world"]
assert world["at"] == origin
[bakery] = [e for e in world["exits"] if e["name"] == "Padaria da Ponte"]
assert bakery in world["places"]
assert "Marta" not in str(found) and "Davi" not in str(found)
inside = step("travel", bakery["id"])
assert inside["place"] == bakery["name"]
assert dict(id=origin, name="Farol") in inside["world"]["exits"]
for secret in ("worldPlans", "Manter o forno aceso", "Organizar a ronda",
               "Garantir farinha para a vila", "Ganhar o concurso de pães",
               "O fornecedor mudou de caminho"):
    assert secret not in str(inside)
people = {p["name"]: p["id"] for p in inside["people"]}
assert set(people) == {"Marta", "Davi"}
message = "Guarde a fita lilás de Marta"
assert step("talk", people["Davi"], message)["turns"][-1]["speaker"] == "Davi"
assert message not in memory(people["Marta"])
assert memory(people["Davi"]).count(message) == 1

step("travel", origin)
assert step("act", text=search)["world"] == world
journal = investigate()
[quest] = [q for q in journal["quests"] if q["name"] == "Localizar a remessa de farinha"]
qid = quest["id"]
assert quest["state"] == "offered" and len(quest["clues"]) == 1
step("accept", qid)
assert step("travel", bakery["id"])["people"] == inside["people"]
assert memory(people["Davi"]).count(message) == 1
assert message not in memory(people["Marta"])
quests = investigate()["quests"]
assert len(quests) == 2
[current] = [q for q in quests if q["id"] == qid]
assert current["here"] and len(current["clues"]) == 2
assert step("solve", qid, "Sigo a carroça azul e trago a farinha")["journal"]["pending"]
step("approve")
paid = step("pay", qid)["journal"]
assert paid["gold"] == journal["gold"] + quest["reward"] == journal["gold"] + 10
s.t.call(s.p, s.body("pay") | dict(target=qid), 409)
assert s.state()["journal"] == paid
print("OK descoberta, retorno, memória privada, pistas e recompensa única")
