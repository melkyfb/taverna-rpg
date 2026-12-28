mod expansion;
use super::*;
pub use expansion::{catalog, expand};
use std::collections::BTreeSet;

fn places(g: &Value) -> &[Value] {
    g["book"][4]["places"].as_array().map_or(&[], Vec::as_slice)
}

pub(super) fn known(g: &Value, id: usize) -> bool {
    g["at"] == id
        || g["turns"]
            .as_array()
            .is_some_and(|ts| ts.iter().any(|t| t["place"] == places(g)[id]["name"]))
        || g["links"]
            .as_array()
            .is_some_and(|edges| edges.iter().any(|e| e[0] == id || e[1] == id))
}

fn exits(g: &Value) -> BTreeSet<usize> {
    let mut ids = BTreeSet::new();
    let Some(at) = g["at"].as_u64() else {
        return ids;
    };
    let mut add = |v: &Value| {
        if let Some(i) = v
            .as_u64()
            .filter(|i| *i != at && *i < places(g).len() as u64)
        {
            ids.insert(i as usize);
        }
    };
    if let Some(p) = places(g).get(at as usize) {
        add(&p["next"]);
        for e in g["links"].as_array().into_iter().flatten() {
            if e[0] == at {
                add(&e[1])
            } else if e[1] == at {
                add(&e[0])
            }
        }
    }
    ids
}

pub fn public(g: &Value) -> Value {
    let mut discovered = vec![];
    let mut routes = vec![];
    let adjacent = exits(g);
    for (id, p) in places(g).iter().enumerate() {
        let name = known(g, id).then_some(&p["name"]);
        let item = json!({"id":id,"name":name});
        if name.is_some() {
            discovered.push(item.clone())
        }
        if adjacent.contains(&id) {
            routes.push(item)
        }
    }
    json!({"at":g["at"],"places":discovered,"exits":routes})
}

pub fn travel(g: &mut Value, id: usize) -> Result<(), S> {
    if !exits(g).contains(&id) {
        return Err(S::CONFLICT);
    }
    g["at"] = json!(id);
    Ok(())
}

pub fn link(g: &mut Value, name: &str) -> Result<usize, S> {
    let name = name.trim();
    let at = g["at"].as_u64().ok_or(S::CONFLICT)? as usize;
    if name.is_empty() || at >= places(g).len() || !(g["links"].is_null() || g["links"].is_array())
    {
        return Err(S::CONFLICT);
    }
    let key = name.to_lowercase();
    let id = match places(g).iter().position(|p| {
        p["name"]
            .as_str()
            .is_some_and(|n| n.trim().to_lowercase() == key)
    }) {
        Some(i) if i != at && known(g, i) => i,
        Some(_) => return Err(S::CONFLICT),
        None => {
            let list = g["book"][4]["places"].as_array_mut().ok_or(S::CONFLICT)?;
            list.push(json!({"name":name,"next":at}));
            list.len() - 1
        }
    };
    if g["links"].is_null() {
        g["links"] = json!([])
    }
    let edge = json!([at.min(id), at.max(id)]);
    let edges = g["links"].as_array_mut().ok_or(S::CONFLICT)?;
    if !edges.contains(&edge) {
        edges.push(edge)
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Value {
        json!({"book":story::sample(false),"at":0,"turns":[{"place":"Farol"}]})
    }

    #[test]
    fn legacy_exit_hides_unvisited_name() {
        let mut g = game();
        assert_eq!(
            public(&g),
            json!({"at":0,"places":[{"id":0,"name":"Farol"}],"exits":[{"id":1,"name":null}]})
        );
        assert!(link(&mut g, "praça").is_err());
        travel(&mut g, 1).unwrap();
        assert_eq!(public(&g)["exits"][0]["name"], "Farol");
        g["turns"]
            .as_array_mut()
            .unwrap()
            .push(json!({"place":"Praça"}));
        travel(&mut g, 0).unwrap();
        assert_eq!(public(&g)["exits"][0]["name"], "Praça");
    }

    #[test]
    fn linked_place_is_stable_and_local() {
        let mut g = game();
        assert_eq!(link(&mut g, "Padaria"), Ok(2));
        let saved = g.clone();
        assert_eq!(link(&mut g, " padaria "), Ok(2));
        assert_eq!(g, saved);
        assert_eq!(public(&g)["places"][1]["name"], "Padaria");
        travel(&mut g, 2).unwrap();
        assert!(travel(&mut g, 1).is_err());
        assert_eq!(g["at"], 2);
        travel(&mut g, 0).unwrap();
        assert_eq!(g, saved);
        travel(&mut g, 1).unwrap();
        assert!(travel(&mut g, 2).is_err());
        assert_eq!(link(&mut g, "Padaria"), Ok(2));
        travel(&mut g, 2).unwrap();
        travel(&mut g, 1).unwrap();
    }
}

#[cfg(test)]
mod growth_tests {
    use super::*;
    fn game() -> Value {
        json!({"book":story::sample(false),"at":0,"action":"Procuro uma padaria para trabalhar","turns":[{"place":"Farol"}],"found":[],"present":0})
    }
    #[test]
    fn suggested_actions_survive_repeated_look() {
        let mut g = game();
        let repeated = json!({"kind":"look","text":"A porta se abre novamente."});
        g["action"] = json!("Investigar os arredores");
        turn::accept(&mut g, repeated.clone(), &Value::Null).unwrap();
        assert_eq!(g["phase"], "confirm");
        assert_eq!(g["found"], json!([]));
        turn::clear(&mut g);
        g["action"] = json!("Caminhar até o próximo local");
        turn::accept(&mut g, repeated.clone(), &Value::Null).unwrap();
        assert_eq!(g["at"], 1);
        assert!(!g["turns"].to_string().contains("novamente"));
        g["action"] = json!("Caminhar até o próximo local se for seguro");
        turn::accept(&mut g, repeated, &Value::Null).unwrap();
        assert_eq!(g["at"], 1);
    }
    #[test]
    fn discovery_requires_a_route_before_narration() {
        let mut g = game();
        g["phase"] = json!("ready");
        progress::init(&mut g, &json!(1));
        g["action"] = json!("Procuro uma padaria para trabalhar. Gostaria de conhecer a dona.");
        let before = g.clone();
        for destination in ["Farol", "Praia da Vila", "Biblioteca do Vale"] {
            let wrong = json!({"kind":"look","text":"Você encontra um caminho.","expansion":{"place":destination,"people":[]}});
            assert!(turn::accept(&mut g, wrong, &Value::Null).is_err());
            assert_eq!(g, before);
        }
        let reply = json!({"kind":"look","text":"A porta da Padaria da Vila está entreaberta.","risk":false,"attr":0,"dc":10,"skill":null,"mode":0,"reason":""});
        assert!(turn::accept(&mut g, reply.clone(), &Value::Null).is_err());
        assert_eq!(g, before);
        let prompt = turn::prompt(&g, &Value::Null, &Value::Null, &Value::Null);
        assert!(prompt.contains(r#""expansion":{"place""#));
        assert!(prompt.contains("Padaria") && !prompt.contains("Lontra gentil"));
        let mut valid = reply;
        valid["expansion"] = json!({"place":"Padaria da Vila","people":[{"name":"Ana","profile":"Padeira da vila","motive":"Manter a loja aberta"}]});
        turn::accept(&mut g, valid, &Value::Null).unwrap();
        assert_eq!(
            progress::command(&mut g, "travel", Some(2), ""),
            Ok(Some(false))
        );
        assert_eq!(memory::present(&g).unwrap()["name"], "Ana");
        assert_eq!(
            progress::command(&mut g, "travel", Some(0), ""),
            Ok(Some(false))
        );
        g["action"] = json!("Procuro uma pista sobre a padaria");
        turn::accept(
            &mut g,
            json!({"kind":"search","text":"Você examina o chão."}),
            &Value::Null,
        )
        .unwrap();
    }
    #[test]
    fn discover_once_and_keep_private() {
        let mut g = game();
        let proposal = turn::mock(&g);
        turn::accept(&mut g, proposal.clone(), &Value::Null).unwrap();
        assert_eq!(g["at"], 0);
        assert_eq!(g["book"][4]["places"][2]["name"], "Padaria da Ponte");
        assert_eq!(g["book"][4]["cast"][3]["place"], 2);
        assert_eq!(g["book"][2][3]["npc"], 2);
        assert_eq!(g["book"][3][7]["place"], 2);
        assert!(!g["turns"].to_string().contains("monopólio"));
        let before = g["book"].clone();
        g["action"] = json!("Procuro a padaria");
        turn::accept(&mut g, proposal, &Value::Null).unwrap();
        assert_eq!(g["book"], before);
    }
    #[test]
    fn expansion_cannot_publish_secret_or_swallow_search() {
        let mut g = game();
        let mut p = turn::mock(&g);
        p["expansion"]["quest"]["hints"][0] = p["expansion"]["faction"]["goal"].clone();
        assert!(turn::accept(&mut g, p, &Value::Null).is_err());
        let mut p = turn::mock(&g);
        p["expansion"]["place"] = json!("Padaria da Praça");
        assert!(turn::accept(&mut g, p, &Value::Null).is_err());
        let p = turn::mock(&g);
        turn::accept(&mut g, p, &Value::Null).unwrap();
        assert!(!turn::safe(&g, "Obter o  monopólio da farinha"));
        travel(&mut g, 2).unwrap();
        g["action"] = json!("Investigo a padaria");
        assert_eq!(turn::mock(&g)["kind"], "search");
    }
    #[test]
    fn protect_profiles_and_unpublished_hints() {
        let mut g = game();
        let proposal = catalog(&g).unwrap();
        for secret in [json!("Praça"), proposal["faction"]["goal"].clone()] {
            let mut p = proposal.clone();
            p["people"][0]["profile"] = secret;
            assert!(expand(&mut g.clone(), &p).is_err());
        }
        for path in [
            "/place",
            "/people/0/name",
            "/people/0/profile",
            "/quest/task",
            "/quest/hints/1",
        ] {
            let mut p = proposal.clone();
            *p.pointer_mut(path).unwrap() = json!("Destino com pista oculta");
            p["quest"]["hints"][0] = json!("Pista oculta");
            assert!(expand(&mut g.clone(), &p).is_err(), "{path}");
        }
        assert!(turn::safe(&g, "Na Praça"));
        g["target"] = json!(0);
        assert!(!turn::safe(&g, "Na Praça"));
    }
    #[test]
    fn bad_expansion_is_atomic() {
        let mut g = game();
        let initial = g.clone();
        let mut p = turn::mock(&g);
        p["expansion"]["quest"]["gold"] = json!(500);
        assert!(turn::accept(&mut g, p, &Value::Null).is_err());
        assert_eq!(g, initial);
        let mut p = turn::mock(&g);
        p["expansion"]["people"][1]["name"] = json!("Teo");
        assert!(turn::accept(&mut g, p, &Value::Null).is_err());
        assert_eq!(g, initial);
    }
    #[test]
    fn children_cannot_receive_freeform_expansions() {
        let mut g = game();
        g["child"] = json!(true);
        let mut p = turn::mock(&g);
        p["expansion"]["place"] = json!("Local fora do catálogo");
        turn::accept(&mut g, p, &Value::Null).unwrap();
        assert!(!g.to_string().contains("fora do catálogo"));
        assert_eq!(g["book"][4]["places"][2]["name"], "Padaria da Ponte");
    }
}
