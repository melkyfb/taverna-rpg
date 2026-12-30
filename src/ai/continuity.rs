use super::*;

fn key(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

// After opening, a refresh must respect declined presence in legacy scenes.
fn can_refresh(g: &Value) -> bool {
    g["turns"].as_array().is_some_and(Vec::is_empty)
        || memory::present(g).is_some()
        || memory::candidate(g).is_none()
}

pub(super) fn appearance_id(g: &Value, source: &str, label: &str) -> Result<usize, &'static str> {
    let label = label.trim();
    let at = g["at"].as_u64().ok_or("invalid")? as usize;
    if g["child"] != false
        || g["book"][4]["places"].get(at).is_none()
        || !can_refresh(g)
        || !(2..=60).contains(&label.chars().count())
        || label.chars().any(char::is_control)
        || !label.chars().any(char::is_alphabetic)
        || !source.contains(label)
        || !turn::safe(g, label)
        || !turn::safe(g, source)
    {
        return Err("invalid");
    }
    let cast = g["book"][4]["cast"].as_array().ok_or("invalid")?;
    let name = key(label);
    let mut count = 0;
    for (id, n) in cast.iter().enumerate() {
        if key(n["name"].as_str().ok_or("invalid")?) == name {
            return (n["place"] == at).then_some(id).ok_or("invalid");
        }
        if n["place"] == at && n["origin"] == "appearance" {
            count += 1;
        }
    }
    if count >= 4 {
        return Err("invalid");
    }
    Ok(cast.len())
}

pub(super) fn introduce(g: &mut Value, source: &str, label: &str) -> Result<usize, &'static str> {
    let id = appearance_id(g, source, label)?;
    let at = g["at"].clone();
    let label = label.trim();
    let cast = g["book"][4]["cast"].as_array_mut().unwrap();
    if id < cast.len() {
        return Ok(id);
    }
    cast.push(json!({"name":label,"profile":label,"place":at,"origin":"appearance"}));
    Ok(id)
}

fn narration(g: &Value, t: &Value) -> bool {
    t["place"].is_string()
        && t["place"] == turn::place(g)
        && (t["from"].is_null() || t["from"] == t["place"])
        && t["text"].as_str().is_some_and(|s| !s.trim().is_empty())
        && [
            "speaker",
            "target",
            "roll",
            "clue",
            "journalEntry",
            "system",
        ]
        .iter()
        .all(|k| t[*k].is_null())
        && (t["note"].is_null() || t["note"] == "")
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn similar(a: &[String], b: &[String]) -> bool {
    use std::collections::HashSet;
    if a.len().min(b.len()) < 20 {
        return a == b;
    }
    let left: HashSet<_> = a.windows(3).collect();
    let right: HashSet<_> = b.windows(3).collect();
    let shared = left.intersection(&right).count();
    shared * 100 >= 85 * (left.len() + right.len() - shared)
}

#[derive(PartialEq)]
pub(super) enum Focus {
    Source,
    Open,
    Explain,
    Other,
}

pub(super) fn focus(action: &str) -> Focus {
    let tokens = words(action);
    let mut it = tokens.iter().map(String::as_str).peekable();
    while let Some(word) = it.next() {
        match word {
            "não" | "sem" | "evito" => break,
            "sigo" | "seguir" => {
                if matches!(it.peek(), Some(&"o" | &"a" | &"um" | &"uma")) {
                    it.next();
                }
                if matches!(
                    it.next(),
                    Some("cheiro" | "aroma" | "odor" | "som" | "ruído" | "barulho" | "eco")
                ) {
                    return Focus::Source;
                }
            }
            "abro" | "abrir" | "desdobro" => return Focus::Open,
            "explique" | "explicar" | "explica" | "significa" => return Focus::Explain,
            _ => {}
        }
    }
    Focus::Other
}

impl Focus {
    pub(super) fn instruction(&self) -> &'static str {
        match self {
            Self::Source => {
                "Indique a origem perceptível ou até onde o sinal pode ser seguido aqui, sem viajar. Use look."
            }
            Self::Open => {
                "Diga se o objeto abre e o que se vê, ou qual obstáculo impede a abertura."
            }
            Self::Explain => {
                "Explique o último fato ou pista já revelada em termos concretos, sem inventar outra pista."
            }
            Self::Other => "",
        }
    }
}

fn scene(g: &Value) -> impl Iterator<Item = &Value> {
    let place = turn::place(g);
    g["turns"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .take_while(move |t| {
            t["kind"] != "move"
                && t["place"] == place
                && (t["from"].is_null() || t["from"] == place)
        })
        .filter(|t| narration(g, t) && (t["origin"].is_null() || t["origin"] == "gm"))
}

// Quote only the latest local observation, never infer success from a player's request.
pub(super) fn object_context(g: &Value) -> Option<&str> {
    let tokens = words(g["action"].as_str()?);
    let object = tokens
        .iter()
        .skip_while(|w| {
            !matches!(
                w.as_str(),
                "abro" | "abrir" | "desdobro" | "leio" | "examino" | "fecho" | "verifico"
            )
        })
        .skip(1)
        .find(|w| w.chars().count() >= 4)?;
    let text = scene(g)
        .take(32)
        .filter_map(|t| t["text"].as_str())
        .find(|text| words(text).contains(object))?;
    // Keep a Unicode-safe window around the object, even near the end of a long turn.
    let mut offset = text.len();
    for part in text.split_inclusive(|c: char| !c.is_alphanumeric()).rev() {
        offset -= part.len();
        if part
            .trim_end_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
            == *object
        {
            let start = text[..offset]
                .char_indices()
                .rev()
                .nth(199)
                .map_or(0, |(i, _)| i);
            let tail = &text[start..];
            return Some(&tail[..tail.char_indices().nth(600).map_or(tail.len(), |(i, _)| i)]);
        }
    }
    None
}

// Only flag a recap for a concrete request, never merely because a setting recurs.
pub(super) fn stalled(g: &Value, text: &str) -> bool {
    let lower = text.to_lowercase();
    let progress: &[&str] = match focus(g["action"].as_str().unwrap_or_default()) {
        Focus::Source => &[
            "vem ",
            "vindo ",
            "parte de",
            "sai ",
            "origem",
            "fonte",
            "emana",
            "conduz",
            "leva ",
            "até ",
            "mais forte",
            "intensifica",
            "encontra",
            "perde",
            "dissipa",
            "escapa",
            "brota",
            "provém",
            "impossível",
        ],
        Focus::Open => &[
            "abre", " abert", "trancad", "bloque", "imped", "revela", "dentro", "desdobra",
            "atrás", "resiste", "encontra",
        ],
        _ => return false,
    };
    if progress.iter().any(|s| lower.contains(s)) {
        return false;
    }
    let mut previous = Vec::new();
    for t in scene(g).take(5) {
        let tokens = words(t["text"].as_str().unwrap());
        if !previous.contains(&tokens) {
            previous.push(tokens);
        }
    }
    let mut current = words(text);
    current.sort();
    current.dedup();
    current
        .iter()
        .filter(|w| {
            w.chars().count() >= 4
                && !matches!(
                    w.as_str(),
                    "para"
                        | "pela"
                        | "pelo"
                        | "você"
                        | "como"
                        | "ainda"
                        | "quando"
                        | "sobre"
                        | "entre"
                        | "mesmo"
                        | "mais"
                        | "enquanto"
                        | "apenas"
                        | "onde"
                        | "está"
                        | "cada"
                        | "essa"
                        | "esse"
                        | "isso"
                        | "dela"
                        | "dele"
                        | "tudo"
                        | "aqui"
                        | "seus"
                        | "suas"
                )
                && previous.iter().filter(|old| old.contains(w)).count() >= 2
        })
        .count()
        >= 3
}

pub(super) fn repeated(g: &Value, text: &str) -> bool {
    let current = words(text);
    let place = turn::place(g);
    g["turns"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .take_while(|t| {
            t["kind"] != "move"
                && t["place"] == place
                && (t["from"].is_null() || t["from"] == place)
        })
        .filter(|t| {
            narration(g, t)
                && ((t["origin"] == "gm" && matches!(t["kind"].as_str(), Some("opening" | "look")))
                    || (t.get("origin").is_none()
                        && t.get("kind").is_none()
                        && turn::intent(t) == "look"))
        })
        .take(3)
        .any(|t| similar(&current, &words(t["text"].as_str().unwrap())))
}

pub(super) fn recoverable(g: &Value, t: &Value) -> bool {
    g["child"] == false
        && g["phase"] == "ready"
        && !memory::legacy(g)
        && !progress::locked(g)
        && can_refresh(g)
        && narration(g, t)
        && ((t.get("origin").is_none() && t.get("kind").is_none())
            || (t["origin"] == "gm"
                && matches!(t["kind"].as_str(), Some("opening" | "look" | "appearance"))))
}

pub(super) fn recover(g: &mut Value, index: usize, label: &str) -> Result<(), S> {
    let t = g["turns"]
        .get(index)
        .filter(|t| recoverable(g, t))
        .ok_or(S::CONFLICT)?;
    let source = t["text"].as_str().unwrap().to_owned();
    let next = g["book"][4]["cast"].as_array().unwrap().len();
    let mut entry = json!({
        "origin":"system", "kind":"introduce", "journalEntry":true,
        "place":turn::place(g), "action":"", "text":format!("{} entrou em cena.",label.trim()),
        "options":g["turns"].as_array().unwrap().last().unwrap()["options"]
    });
    memory::record(g, &mut entry);
    if introduce(g, &source, label).map_err(|_| S::CONFLICT)? == next {
        memory::refresh(g, &mut entry);
        g["turns"].as_array_mut().unwrap().push(entry);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn game() -> Value {
        json!({"book":story::sample(false),"child":false,"found":[],"at":0,"action":"","turns":[]})
    }
    fn enter(g: &mut Value, label: &str) {
        turn::accept(
            g,
            json!({"kind":"look","text":format!("Surge {label}."),"appearance":label}),
            &Value::Null,
        )
        .unwrap()
    }
    #[test]
    fn declined_legacy_presence_stays_private() {
        let mut g = game();
        g["present"] = Value::Null;
        g["turns"] = json!([{"place":"Farol","text":"Uma brisa sopra."}]);
        g["action"] = json!("Observo");
        let cast = g["book"][4]["cast"].clone();
        enter(&mut g, "Ana");
        assert_eq!(g["book"][4]["cast"], cast);
        assert!(g["present"].is_null());
        assert!(memory::present_all(&g).is_empty());
        assert!(g["turns"][1]["after"].is_null());
        assert!(!recoverable(&g, &g["turns"][1]));
    }
    #[test]
    fn witnesses_only_after_arrival() {
        let mut g = game();
        enter(&mut g, "Íris");
        assert_eq!(g["turns"][0]["after"], json!([0, 2]));
        g["target"] = json!(0);
        g["action"] = json!("Olá");
        turn::accept(
            &mut g,
            json!({"kind":"talk","text":"Bom dia!"}),
            &Value::Null,
        )
        .unwrap();
        let prior = g["turns"].clone();
        g["action"] = json!("Observo a viajante de capa verde");
        let raw = turn::mock(&g);
        turn::accept(&mut g, raw, &Value::Null).unwrap();
        assert_eq!(
            &g["turns"].as_array().unwrap()[..2],
            prior.as_array().unwrap()
        );
        assert!(memory::heard(&g["turns"][1], 0));
        assert!(!memory::heard(&g["turns"][1], 3));
        assert_eq!(g["turns"][2]["before"], json!([0, 2]));
        assert_eq!(g["turns"][2]["after"], json!([0, 2, 3]));
        assert_eq!(g["book"][4]["cast"][3]["profile"], "viajante de capa verde");
    }
    #[test]
    fn empty_place_and_old_response() {
        let mut g = game();
        g["book"][4]["cast"] = json!([]);
        turn::accept(
            &mut g,
            json!({"kind":"look","text":"Silêncio."}),
            &Value::Null,
        )
        .unwrap();
        g["action"] = json!("Observo");
        enter(&mut g, "Ana");
        assert!(g["turns"][1]["before"].is_null());
        assert_eq!(g["turns"][1]["after"], 0);
        assert_eq!(memory::present_all(&g)[0]["name"], "Ana");
    }
    #[test]
    fn character_limits_before_quota() {
        for (n, ok) in [(1, false), (2, true), (60, true), (61, false)] {
            let label = "á".repeat(n);
            assert_eq!(introduce(&mut game(), &label, &label).is_ok(), ok);
        }
    }
    #[test]
    fn group_recovery_uses_initial_narration_only() {
        let mut g = game();
        g["phase"] = json!("ready");
        g["present"] = json!(0);
        g["turns"] = json!([{"place":"Farol","origin":"gm","kind":"look","text":"Surge Íris.",
            "messages":[{"role":"npc","text":"Conheço Ana."},{"role":"gm","text":"Surge Eva."}]}]);
        assert!(recover(&mut g, 0, "Ana").is_err());
        assert!(recover(&mut g, 0, "Eva").is_err());
        recover(&mut g, 0, "Íris").unwrap();
    }
    #[test]
    fn legacy_narration_requires_local_public_text() {
        let mut g = game();
        g["phase"] = json!("ready");
        g["present"] = json!(0);
        g["turns"] = json!([{"place":"Farol","text":"Surge Íris.","action":"Ana"}]);
        for (field, value) in [
            ("place", Value::Null),
            ("speaker", json!("Lia")),
            ("roll", json!({})),
            ("clue", json!("pista")),
            ("journalEntry", json!(true)),
            ("origin", json!("system")),
        ] {
            let mut bad = g.clone();
            bad["turns"][0][field] = value;
            assert!(recover(&mut bad, 0, "Íris").is_err());
        }
        for journal in [
            json!({"pending":{}}),
            json!({"ending":{}}),
            json!({"armed":true}),
        ] {
            let mut blocked = g.clone();
            blocked["journal"] = journal;
            assert!(recover(&mut blocked, 0, "Íris").is_err());
        }
        let mut alone = g.clone();
        alone["present"] = Value::Null;
        assert!(recover(&mut alone, 0, "Íris").is_err());
        assert!(memory::present_all(&alone).is_empty());
        assert!(recover(&mut g, 0, "Ana").is_err());
        recover(&mut g, 0, "Íris").unwrap();
        assert_eq!(g["turns"][1]["after"], json!([0, 2]));
    }
    #[test]
    fn limits_and_privacy() {
        let mut g = game();
        for label in [
            "Ana Clara",
            "ANA  clara",
            "Lia",
            "Bia",
            "Nina",
            "Eva",
            "Rita",
            "A",
        ] {
            enter(&mut g, label);
        }
        assert_eq!(g["book"][4]["cast"][5]["name"], "Eva");
        assert_eq!(g["book"][4]["cast"].as_array().unwrap().len(), 6);
        let mut g = game();
        for (i, label) in ["Teo", "Ajudar os amigos", "Ausente", "X"]
            .iter()
            .enumerate()
        {
            turn::accept(
                &mut g,
                json!({"kind":"look","text":format!("X aparece {i}."),"appearance":label}),
                &Value::Null,
            )
            .unwrap();
        }
        for label in ["Teo", "Ajudar os amigos"] {
            assert!(
                turn::accept(
                    &mut g,
                    json!({"kind":"look","text":label,"appearance":label}),
                    &Value::Null
                )
                .is_err()
            );
        }
        g["child"] = json!(true);
        enter(&mut g, "Ana");
        assert_eq!(g["book"][4]["cast"].as_array().unwrap().len(), 2);
    }
}
