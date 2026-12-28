use super::*;
const BAD: &str = "invalid";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expansion {
    place: String,
    #[serde(default)]
    people: Vec<Person>,
    faction: Option<Goal>,
    antagonist: Option<Goal>,
    quest: Option<Quest>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Person {
    name: String,
    profile: String,
    motive: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Goal {
    name: String,
    goal: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Quest {
    task: String,
    conflict: String,
    hints: [String; 2],
    gold: u8,
}

fn key(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn clean(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
}
fn unique(rows: &Value, field: &str, s: &str) -> bool {
    rows.as_array()
        .into_iter()
        .flatten()
        .all(|row| key(row[field].as_str().unwrap_or_default()) != key(s))
}

pub fn catalog(g: &Value) -> Option<Value> {
    let a = g["action"].as_str()?.to_lowercase();
    let current = turn::place(g);
    if a.contains("padaria") && current != "Padaria da Ponte" {
        Some(json!({"place":"Padaria da Ponte","people":[
            {"name":"Marta","profile":"Padeira que conhece a vila","motive":"Manter o forno aceso"},
            {"name":"Davi","profile":"Entregador atento","motive":"Organizar a ronda"}],
            "faction":{"name":"Liga do Trigo","goal":"Garantir farinha para a vila"},
            "antagonist":{"name":"Silas","goal":if g["child"]==true{"Ganhar o concurso de pães"}else{"Obter o monopólio da farinha"}},
            "quest":{"task":"Localizar a remessa de farinha","conflict":"O fornecedor mudou de caminho","gold":10,"hints":["Um rastro de farinha segue até a ponte.","A lista no balcão menciona uma carroça azul."]}}))
    } else if a.contains("biblioteca") && current != "Biblioteca do Vale" {
        Some(
            json!({"place":"Biblioteca do Vale","people":[{"name":"Iara","profile":"Guardiã dos livros","motive":"Preservar as histórias do vale"}],
        "quest":{"task":"Recuperar o atlas","conflict":"O índice perdeu uma página","gold":5,"hints":["Uma página numerada indica o corredor dos mapas.","O livro de empréstimos aponta para a estante alta."]}}),
        )
    } else {
        None
    }
}

pub fn expand(g: &mut Value, proposal: &Value) -> Result<(), &'static str> {
    let e: Expansion = serde_json::from_value(proposal.clone()).map_err(|_| BAD)?;
    if !clean(&e.place, 80) || e.people.len() > 2 {
        return Err(BAD);
    }
    let mut draft = g.clone();
    let original = places(g).len();
    let name = key(&e.place);
    let matched = places(g)
        .iter()
        .find(|p| key(p["name"].as_str().unwrap_or_default()) == name);
    let label = matched
        .and_then(|p| p["name"].as_str())
        .unwrap_or(e.place.trim());
    if g["book"][4]["places"][g["at"].as_u64().ok_or(BAD)? as usize]["name"] == label {
        return Ok(());
    }
    let id = link(&mut draft, label).map_err(|_| BAD)?;
    // Returning to an existing place never regenerates its cast, loot or quests.
    if id < original {
        *g = draft;
        return Ok(());
    }
    let mut published = vec![(e.place.as_str(), None)];
    for person in &e.people {
        published.extend([
            (person.name.as_str(), None),
            (person.profile.as_str(), None),
        ]);
    }
    if let Some(q) = &e.quest {
        published.push((&q.task, None));
        for (i, hint) in q.hints.iter().enumerate() {
            published.push((hint, Some(i)));
        }
    }
    for (value, own_hint) in published {
        let text = key(value);
        let contains = |secret: &str| text.contains(&key(secret));
        if !turn::safe(g, value)
            || places(g)
                .iter()
                .enumerate()
                .any(|(i, p)| !known(g, i) && p["name"].as_str().is_some_and(contains))
            || e.people.iter().any(|n| contains(&n.motive))
            || e.quest.as_ref().is_some_and(|q| {
                contains(&q.conflict)
                    || q.hints
                        .iter()
                        .enumerate()
                        .any(|(i, h)| Some(i) != own_hint && contains(h))
            })
            || [e.faction.as_ref(), e.antagonist.as_ref()]
                .into_iter()
                .flatten()
                .any(|plan| contains(&plan.goal))
        {
            return Err(BAD);
        }
    }
    let origin = g["at"].as_u64().ok_or(BAD)?;
    let cast = draft["book"][4]["cast"].as_array_mut().ok_or(BAD)?;
    let npc = cast.len();
    for person in e.people {
        if !clean(&person.name, 60)
            || !clean(&person.profile, 240)
            || !clean(&person.motive, 240)
            || cast
                .iter()
                .any(|n| key(n["name"].as_str().unwrap_or_default()) == key(&person.name))
        {
            return Err(BAD);
        }
        cast.push(json!({"name":person.name.trim(),"role":"ally","profile":person.profile,"motive":person.motive,"place":id}));
    }
    for (kind, group) in [("faction", e.faction), ("antagonist", e.antagonist)] {
        if let Some(group) = group {
            if !clean(&group.name, 80) || !clean(&group.goal, 240) {
                return Err(BAD);
            }
            let plans = &mut draft["worldPlans"];
            if plans.is_null() {
                *plans = json!([])
            }
            let rows = plans.as_array_mut().ok_or(BAD)?;
            if let Some(existing) = rows.iter_mut().find(|r| {
                r["kind"] == kind && key(r["name"].as_str().unwrap_or_default()) == key(&group.name)
            }) {
                existing["places"]
                    .as_array_mut()
                    .ok_or(BAD)?
                    .push(json!(id));
            } else {
                rows.push(
                    json!({"kind":kind,"name":group.name.trim(),"goal":group.goal,"places":[id]}),
                );
            }
        }
    }
    if let Some(q) = e.quest {
        let book = &mut draft["book"];
        if book[4]["cast"][npc].is_null()
            || !clean(&q.task, 240)
            || !clean(&q.conflict, 240)
            || !matches!(q.gold, 5 | 10 | 15)
            || !unique(&book[2], "task", &q.task)
        {
            return Err(BAD);
        }
        let quests = book[2].as_array_mut().ok_or(BAD)?;
        let quest = quests.len();
        quests.push(json!({"task":q.task.trim(),"conflict":q.conflict,"gold":q.gold,"npc":npc,"place":id,"state":"hidden"}));
        for (hint, place) in q.hints.iter().zip([origin as usize, id]) {
            if !clean(hint, 240) || !unique(&book[3], "hint", hint) {
                return Err(BAD);
            }
            book[3].as_array_mut().ok_or(BAD)?.push(
                json!({"quest":quest,"place":place,"when":"Investigar o local","hint":hint.trim()}),
            );
        }
    }
    *g = draft;
    Ok(())
}
