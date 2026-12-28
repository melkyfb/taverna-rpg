// Only confirmed scene facts enter the journal. The hidden clock stays in the game.
use super::*;
const BAD: S = S::CONFLICT;
fn child(g: &Value) -> bool {
    g["child"] == true
}
fn index(g: &Value) -> usize {
    g["journal"]["marks"].as_array().unwrap().len()
}
fn total(g: &Value) -> usize {
    g["book"][1].as_array().unwrap().len()
}
fn armed(g: &Value) -> bool {
    !child(g) && g["clock"] == g["book"][4]["clock"]["segments"]
}
fn recovery(g: &Value) -> bool {
    !child(g)
        && index(g) + 1 == total(g)
        && g["journal"]["recovered"] != true
        && g["journal"]["marks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["status"] == "Contornado")
}
pub fn init(g: &mut Value, gold: &Value) {
    if g["journal"].is_null()
        && g["turns"].as_array().is_some_and(|x| !x.is_empty())
        && g["phase"] == "ready"
    {
        g["journal"] = json!({"gold":gold,"marks":[],"quests":[],"day":1,"objective":g["book"][0]["conflict"],"child":child(g)});
        g["clock"] = json!(1);
        g["audit"] = json!([]);
        sync(g);
    }
}
pub fn sync(g: &mut Value) {
    if g["journal"].is_null() {
        return;
    }
    let people = memory::present_all(g);
    let mut quests = g["journal"]["quests"].take();
    for (i, q) in g["book"][2].as_array().unwrap().iter().enumerate() {
        let clues: Vec<_> = g["found"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|id| {
                let clue = &g["book"][3][id.as_u64()? as usize];
                if clue["quest"] != i {
                    return None;
                }
                let n = g["turns"]
                    .as_array()?
                    .iter()
                    .position(|t| t["clue"] == clue["hint"])?;
                Some(json!({"hint":clue["hint"],"turn":n+1}))
            })
            .collect();
        if clues.is_empty() {
            continue;
        }
        let rows = quests.as_array_mut().unwrap();
        let pos=rows.iter().position(|r|r["id"]==i).unwrap_or_else(||{
 rows.push(json!({"id":i,"name":q["task"],"state":"offered","reward":q["gold"],"item":format!("Anotação · {}",q["task"].as_str().unwrap()),"origin":clues[0]["turn"],"owner":"Protagonista"}));rows.len()-1});
        let row = &mut rows[pos];
        row["clues"] = json!(clues);
        row["here"] = json!(people.iter().any(|p| p["id"] == q["npc"]) && g["at"] == q["place"]);
    }
    g["journal"]["quests"] = quests;
    let n = index(g);
    g["journal"]["goal"] = g["book"][1][n]["goal"].clone();
    g["journal"]["armed"] = json!(armed(g));
    g["journal"]["recover"] = json!(recovery(g));
    g["journal"]["total"] = json!(total(g));
}
pub fn locked(g: &Value) -> bool {
    let j = &g["journal"];
    !j.is_null() && (!j["ending"].is_null() || !j["pending"].is_null() || j["armed"] == true)
}
fn tick(g: &mut Value, reason: &str) {
    if child(g) {
        return;
    }
    let value = g["clock"].as_u64().unwrap() + 1;
    g["clock"] = json!(value);
    let entry =
        json!({"cause":reason,"segment":value,"turn":g["turns"].as_array().unwrap().len()+1});
    g["audit"].as_array_mut().unwrap().push(entry)
}
fn mark(g: &mut Value, status: &str) {
    let m = json!({"name":g["journal"]["goal"],"status":status,"turn":g["turns"].as_array().unwrap().len()+1});
    g["journal"]["marks"].as_array_mut().unwrap().push(m);
}
fn end(g: &mut Value, title: &str, description: &str) {
    while index(g) < total(g) {
        g["journal"]["goal"] = Value::Null;
        mark(g, "Encerrado")
    }
    g["journal"]["ending"] = json!({"title":title,"text":description});
}
fn victory(g: &mut Value) {
    if child(g) {
        end(
            g,
            "Festa na vila",
            "Os amigos juntam as pistas e celebram com música.",
        )
    } else if g["journal"]["marks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["status"] == "Contornado")
    {
        end(
            g,
            "Vitória com concessões",
            "O conflito foi resolvido, mas algumas oportunidades ficaram pelo caminho.",
        )
    } else {
        end(
            g,
            "Vitória completa",
            "Você resolveu o conflito e alcançou todos os marcos.",
        )
    }
}
fn quest(g: &mut Value, id: Option<usize>) -> Result<&mut Value, S> {
    let i = id.ok_or(BAD)?;
    g["journal"]["quests"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|q| q["id"] == i)
        .ok_or(BAD)
}
fn local(g: &mut Value, msg: &str) {
    sync(g);
    let t = json!({"place":turn::place(g),"action":"","text":msg,"options":g["turns"].as_array().unwrap().last().unwrap()["options"],"before":g["present"],"after":g["present"],"journalEntry":true});
    g["turns"].as_array_mut().unwrap().push(t);
}
pub fn command(
    g: &mut Value,
    kind: &str,
    id: Option<usize>,
    text: &str,
) -> Result<Option<bool>, S> {
    if g["phase"] != "ready" || g["journal"].is_null() {
        return Ok(None);
    }
    let j = &g["journal"];
    if !j["ending"].is_null() {
        return Err(BAD);
    }
    let pending = j["pending"].clone();
    let failed = j["failed"] == true;
    if !pending.is_null() && !matches!(kind, "approve" | "reject") {
        return Err(BAD);
    }
    if armed(g) && pending.is_null() && !matches!(kind, "intervene" | "yield" | "shelter") {
        return Err(BAD);
    }
    if kind == "travel" {
        let to = id.ok_or(BAD)?;
        if !world::public(g)["exits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["id"] == to && e["name"].is_string())
        {
            return Err(BAD);
        }
        let from = turn::place(g);
        world::travel(g, to)?;
        let place = turn::place(g);
        g["effect"] = json!({"from":from,"place":place});
        g["action"] = json!(format!("Ir para {}", place.as_str().unwrap()));
        g["proposal"] =
            json!({"kind":"move","text":format!("Você chegou a {}.",place.as_str().unwrap())});
        turn::finish(g);
        sync(g);
        return Ok(Some(false));
    }
    let msg = match kind {
        "decline" | "accept" | "pay" => {
            let gold = g["journal"]["gold"].as_u64().unwrap();
            let q = quest(g, id)?;
            match (kind, q["state"].as_str()) {
                ("decline", Some("offered")) => {
                    q["state"] = json!("declined");
                    "Missão recusada. Você pode voltar a ela."
                }
                ("accept", Some("offered" | "declined")) => {
                    q["state"] = json!("accepted");
                    "Missão aceita."
                }
                ("pay", Some("due")) if q["here"] == true => {
                    let sum = gold + q["reward"].as_u64().unwrap();
                    if sum > u32::MAX as u64 {
                        return Err(BAD);
                    }
                    q["state"] = json!("paid");
                    q["receipt"] = q["reward"].clone();
                    g["journal"]["gold"] = json!(sum);
                    "Recompensa recebida e registrada no diário."
                }
                _ => return Err(BAD),
            }
        }
        "advance" | "solve" | "intervene" | "recover" => {
            if text.trim().is_empty() || text.chars().count() > 2000 || failed {
                return Err(BAD);
            }
            let goal = match kind {
                "solve" => {
                    let q = quest(g, id)?;
                    if q["state"] != "accepted"
                        || q["here"] != true
                        || q["clues"].as_array().unwrap().len() != 2
                    {
                        return Err(BAD);
                    }
                    q["name"].clone()
                }
                "intervene" if armed(g) => json!("Conter a ameaça agora"),
                "recover" if recovery(g) => json!("Recuperar uma oportunidade perdida"),
                "advance" if !recovery(g) => g["journal"]["goal"].clone(),
                _ => return Err(BAD),
            };
            g["attempt"] = json!({"kind":kind,"id":id,"goal":goal});
            g["action"] = json!(text.trim());
            g["phase"] = json!("running");
            return Ok(Some(true));
        }
        "approve" | "reject" if !pending.is_null() => {
            if pending["turn"] != g["turns"].as_array().unwrap().len() {
                return Err(BAD);
            }
            g["journal"]["pending"] = Value::Null;
            if kind == "reject" {
                "Proposta recusada. O objetivo segue em aberto."
            } else {
                match pending["kind"].as_str() {
                    Some("solve") => {
                        let q = quest(g, pending["id"].as_u64().map(|x| x as usize))?;
                        if q["state"] != "accepted" || q["here"] != true {
                            return Err(BAD);
                        }
                        q["state"] = json!("due");
                        "Missão resolvida. O responsável reconheceu a dívida."
                    }
                    Some("advance") => {
                        mark(g, "Alcançado");
                        if index(g) == total(g) {
                            victory(g)
                        }
                        "Marco alcançado."
                    }
                    Some("recover") => {
                        g["journal"]["recovered"] = json!(true);
                        "O caminho para o último marco foi reaberto."
                    }
                    Some("intervene") => {
                        end(
                            g,
                            "Vitória com concessões",
                            "A intervenção conteve a ameaça antes do desfecho previsto.",
                        );
                        "A ameaça foi contida."
                    }
                    _ => return Err(BAD),
                }
            }
        }
        "skip" if child(g) || index(g) + 1 < total(g) => {
            if child(g) {
                mark(g, "Com ajuda");
                if index(g) == total(g) {
                    victory(g)
                }
                "Os amigos ajudaram nesta etapa."
            } else {
                mark(g, "Contornado");
                tick(g, "Marco contornado");
                "Oportunidade encerrada. A ameaça avançou."
            }
        }
        "day" if !child(g) => {
            g["journal"]["day"] = json!(g["journal"]["day"].as_i64().unwrap() + 1);
            tick(g, "Um dia se passou");
            "Um dia se passou. A ameaça avançou."
        }
        "quit" => {
            if child(g) {
                end(
                    g,
                    "Festa com amigos",
                    "Com a ajuda dos amigos, a vila se reúne para celebrar.",
                )
            } else {
                end(
                    g,
                    "Caminhos interrompidos",
                    "Você deixou o conflito sem resolução.",
                )
            }
            "A aventura terminou."
        }
        "yield" if armed(g) => {
            end(
                g,
                "Consequência sem intervenção",
                "A ameaça se concretizou. O conflito permaneceu sem solução.",
            );
            "A ameaça se concretizou."
        }
        "shelter" if armed(g) && failed => {
            end(
                g,
                "Abrigo",
                "Você encontrou proteção, mas não conseguiu deter a ameaça.",
            );
            "Você encontrou abrigo."
        }
        _ if !locked(g) => return Ok(None),
        _ => return Err(BAD),
    };
    local(g, msg);
    Ok(Some(false))
}
pub fn result(g: &mut Value) {
    let mut a = g["attempt"].take();
    if a.is_null() {
        return;
    }
    let turns = g["turns"].as_array().unwrap();
    let t = turns.last().unwrap();
    if t["roll"]["outcome"]
        .as_str()
        .is_some_and(|s| s.starts_with("Falha"))
    {
        if a["kind"] == "intervene" {
            g["journal"]["failed"] = json!(true)
        }
    } else if g["proposal"]["resolved"] == true {
        a["turn"] = json!(turns.len());
        a["evidence"] = t["text"].clone();
        g["journal"]["pending"] = a
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn game() -> Value {
        let mut g = json!({"turns":[{"options":[]}],"book":story::sample(false),"child":false,"at":0,"present":0,"found":[],"phase":"ready"});
        init(&mut g, &json!(0));
        g
    }
    fn decide(g: &mut Value, k: &str) {
        assert_eq!(command(g, k, None, "Minha ação").unwrap(), Some(true));
        turn::accept(g, turn::mock(g), &Value::Null).unwrap();
        sync(g);
        command(g, "approve", None, "").unwrap();
    }
    #[test]
    fn armed_is_not_automatic_defeat() {
        let mut g = game();
        for _ in 0..5 {
            command(&mut g, "day", None, "").unwrap();
        }
        assert!(armed(&g));
        assert!(g["journal"]["ending"].is_null());
        assert!(command(&mut g, "day", None, "").is_err());
        let mut other = g.clone();
        command(&mut other, "yield", None, "").unwrap();
        assert_eq!(
            other["journal"]["ending"]["title"],
            "Consequência sem intervenção"
        );
        decide(&mut g, "intervene");
        assert_eq!(g["journal"]["ending"]["title"], "Vitória com concessões");
        assert_eq!(index(&g), 3);
    }
    #[test]
    fn recovery_and_arc() {
        let mut g = game();
        let mut direct = g.clone();
        for _ in 0..3 {
            decide(&mut direct, "advance");
        }
        assert_eq!(direct["journal"]["ending"]["title"], "Vitória completa");
        for _ in 0..2 {
            command(&mut g, "skip", None, "").unwrap();
        }
        assert!(command(&mut g, "advance", None, "Tento").is_err());
        decide(&mut g, "recover");
        decide(&mut g, "advance");
        assert_eq!(g["journal"]["ending"]["title"], "Vitória com concessões");
    }
}
