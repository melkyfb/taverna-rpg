use super::*;

type Range = (usize, usize);
pub(super) struct Pace {
    pub words: Range,
    pub city: Option<Range>,
    pub tokens: u64,
    pub chars: usize,
    guidance: &'static str,
}

impl Pace {
    pub fn instruction(&self) -> String {
        if self.words.1 == 0 {
            return self.guidance.into();
        }
        let (low, high) = self.words;
        let city = self.city.map_or_else(String::new, |(a, b)| {
            format!(" Se a descrição disponível indicar uma cidade, use {a}–{b} palavras.")
        });
        format!(
            "Mire em {low}–{high} palavras, sem mínimo obrigatório.{city} Até {} caracteres em text. Use parágrafos legíveis no chat. {}",
            self.chars, self.guidance
        )
    }
}

fn scene(g: &Value) -> (Range, &'static str) {
    if g["target"].is_number() {
        return ((10, 60), "Responda diretamente.");
    }
    let action = g["action"].as_str().unwrap_or("").trim();
    if action.is_empty() {
        return (
            (400, 700),
            "Situe o jogador, mostre algo em movimento e deixe uma decisão em aberto.",
        );
    }
    let turns = g["turns"].as_array().map_or(&[][..], Vec::as_slice);
    let (effect, prior) = if g["describe"] == true {
        turns.split_last().unwrap_or((&Value::Null, &[]))
    } else {
        (&g["effect"], turns)
    };
    if effect["from"].is_string()
        && effect["place"].is_string()
        && effect["from"] != effect["place"]
    {
        if prior.iter().any(|t| t["place"] == effect["place"]) {
            return ((100, 200), "No retorno, destaque mudanças observáveis.");
        }
        return (
            (150, 350),
            "Na chegada, mostre detalhes úteis para escolher caminhos.",
        );
    }
    if !g["roll"].is_null()
        && (g["clue"].is_string()
            || !g["attempt"].is_null()
            || g["effect"]["note"].as_str().is_some_and(|s| !s.is_empty()))
    {
        return (
            (250, 500),
            "Mostre as consequências perceptíveis do resultado confirmado.",
        );
    }

    if !g["roll"].is_null() || !g["attempt"].is_null() {
        return (
            (100, 200),
            "Respeite o resultado disponível e não antecipe sucesso.",
        );
    }
    let lower = action.to_lowercase();
    let intent = turn::intent(g);
    if intent == "search" || lower.starts_with("explique") || lower.contains("em detalhes") {
        return (
            (100, 250),
            "Desenvolva apenas a informação disponível, sem inventar pistas ou antecipar uma chegada.",
        );
    }
    if action.ends_with('?') && action.split_whitespace().count() <= 12 {
        return ((10, 60), "Responda diretamente.");
    }
    if intent == "move"
        || matches!(
            lower.split_whitespace().next(),
            Some("descanso" | "descansar" | "espero" | "aguardo")
        )
    {
        return (
            (100, 200),
            "Não narre chegada antes da confirmação do motor.",
        );
    }
    ((40, 100), "Priorize a ação imediata.")
}

pub(super) fn select(g: &Value, config: &Value, cap: u64) -> Pace {
    if g["child"] == true {
        return Pace {
            words: (0, 0),
            city: None,
            tokens: cap,
            chars: 1500,
            guidance: "",
        };
    }
    let (base, guidance) = scene(g);
    let factor = match config["narrativeStyle"].as_str() {
        Some("balanced") => 2,
        Some("concise") => 1,
        _ => 3,
    };
    let style = |n: usize| if base == (10, 60) { n } else { n * factor / 3 };
    let arrival = base == (150, 350);
    let max = style(if arrival { 500 } else { base.1 });
    let tokens = cap.min(256 + 4 * max as u64);
    let available = tokens.saturating_sub(256) as usize / 4;
    let scale = |n| style(n) * available / max;
    Pace {
        words: (scale(base.0), scale(base.1)),
        city: arrival.then(|| (scale(300), scale(500))),
        tokens,
        chars: if base.1 <= 100 { 1500 } else { 6000 },
        guidance,
    }
}
