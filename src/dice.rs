use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
pub const CLASSIC: [&str; 6] = [
    "Força",
    "Destreza",
    "Constituição",
    "Inteligência",
    "Sabedoria",
    "Carisma",
];
pub const STORY: [&str; 4] = ["Corpo", "Agilidade", "Mente", "Espírito"];
const BANDS: [&str; 3] = [
    "Falha com consequência",
    "Sucesso com custo",
    "Sucesso completo",
];
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub name: String,
    pub value: i32,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    pub name: String,
    pub role: String,
    pub system: String,
    pub level: u16,
    pub hp: u16,
    pub max: u16,
    pub gold: u32,
    pub stats: Vec<i32>,
    pub skills: Vec<String>,
    pub conditions: Vec<Condition>,
}
fn label(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= 80
}
impl Sheet {
    pub fn valid(&self) -> bool {
        let stats = match self.system.as_str() {
            "D20" => self.stats.len() == 6 && self.stats.iter().all(|v| (1..=20).contains(v)),
            "2D6" => self.stats.len() == 4 && self.stats.iter().all(|v| (-2..=3).contains(v)),
            _ => false,
        };
        stats
            && label(&self.name)
            && label(&self.role)
            && self.level > 0
            && self.max > 0
            && self.hp <= self.max
            && self.skills.len() <= 20
            && self.conditions.len() <= 20
            && self.skills.iter().all(|s| label(s))
            && self
                .conditions
                .iter()
                .all(|c| label(&c.name) && (-5..=5).contains(&c.value))
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub attr: usize,
    pub door: bool,
    pub dc: Option<i32>,
    pub mode: i32,
    pub reason: String,
    pub skill: Option<usize>,
    pub conditions: Vec<usize>,
    pub bonuses: [i32; 5],
}
fn modifier(v: i32) -> i32 {
    (v - 10).div_euclid(2)
}
fn d20(face: i32, m: i32, dc: i32) -> &'static str {
    match face {
        1 => "Falha crítica",
        20 => "Sucesso crítico",
        _ if face + m >= dc => "Sucesso",
        _ => "Falha",
    }
}
fn band(v: i32) -> usize {
    match v {
        ..=6 => 0,
        7..=9 => 1,
        _ => 2,
    }
}
fn select(a: i32, b: i32, mode: i32) -> usize {
    usize::from((b - a) * mode > 0)
}
fn chance(mode: i32, dc: i32, m: i32) -> i32 {
    let mut wins = 0;
    let n = if mode == 0 { 1 } else { 20 };
    for a in 1..=20 {
        for b in 1..=n {
            let f = [a, b][select(a, b, mode)];
            wins += i32::from(d20(f, m, dc).starts_with("Sucesso"));
        }
    }
    wins * 10000 / (20 * n)
}
pub struct Plan {
    pub public: Value,
    mode: i32,
    dc: Option<i32>,
    modifier: i32,
    door: bool,
}
impl Plan {
    pub fn new(s: &Sheet, o: &Options) -> Option<Self> {
        let v = *s.stats.get(o.attr)?;
        let mut public = json!({"system":s.system,"door":o.door,"rules":"dice-1","input":o});
        if s.system == "2D6" {
            if o.dc.is_some()
                || o.mode != 0
                || o.skill.is_some()
                || !o.conditions.is_empty()
                || o.bonuses != [0; 5]
                || !o.reason.is_empty()
                || (o.door && o.attr != 2)
            {
                return None;
            }
            let mut counts = [0; 3];
            for a in 1..=6 {
                for b in 1..=6 {
                    counts[band(a + b + v)] += 1
                }
            }
            public["counts"] = json!(counts);
            public["attribute"] = json!(STORY[o.attr]);
            public["modifier"] = json!(v);
            return Some(Self {
                public,
                mode: 0,
                dc: None,
                modifier: v,
                door: o.door,
            });
        }
        let dc = o.dc?;
        if !(1..=30).contains(&dc)
            || !(-1..=1).contains(&o.mode)
            || o.reason.len() > 400
            || (o.mode != 0 && o.reason.trim().is_empty())
            || (o.door && o.attr != 3)
            || o.bonuses.iter().any(|b| !(-100..=100).contains(b))
        {
            return None;
        }
        let mut mode = o.mode;
        if let Some(i) = o.skill {
            public["skill"] = json!(s.skills.get(i)?);
            mode = (mode + 1).signum();
        }
        let mut state = 0;
        let mut effects = Vec::new();
        for (n, i) in o.conditions.iter().enumerate() {
            if o.conditions[..n].contains(i) {
                return None;
            }
            let effect = s.conditions.get(*i)?;
            state += effect.value;
            effects.push(effect);
        }
        let [rep, prep, pos, help, knowledge] = o.bonuses;
        let raw = [rep, prep, pos, 0, state, help, knowledge];
        let caps = [3, 3, 2, 5, 5, 2, 2];
        let applied: [i32; 7] = std::array::from_fn(|i| raw[i].clamp(-caps[i], caps[i]));
        let sum: i32 = applied.iter().sum();
        let bonus = sum.clamp(-8, 8);
        let m = modifier(v) + bonus;
        public["effects"] = json!(effects);
        public["attribute"] = json!(CLASSIC[o.attr]);
        public["parts"] = json!({"base":modifier(v),"raw":raw,"applied":applied,"excess":raw.iter().sum::<i32>()-bonus,"bonus":bonus});
        public["mode"] = json!(mode);
        public["modifier"] = json!(m);
        public["chance"] = json!(chance(mode, dc, m));
        Some(Self {
            public,
            mode,
            dc: Some(dc),
            modifier: m,
            door: o.door,
        })
    }
    pub fn resolve(&self, mut draw: impl FnMut(i32) -> i32) -> Value {
        let mut result = self.public.clone();
        let (total, outcome, tier) = if let Some(dc) = self.dc {
            let a = draw(20);
            let mut faces = vec![a];
            if self.mode != 0 {
                faces.push(draw(20))
            }
            let index = select(a, *faces.last().unwrap(), self.mode);
            let face = faces[index];
            result["faces"] = json!(faces);
            result["chosen"] = json!(index);
            let outcome = d20(face, self.modifier, dc);
            (
                face + self.modifier,
                outcome,
                if outcome.starts_with("Sucesso") { 2 } else { 0 },
            )
        } else {
            let faces = [draw(6), draw(6)];
            result["faces"] = json!(faces);
            let total = faces.iter().sum::<i32>() + self.modifier;
            (total, BANDS[band(total)], band(total))
        };
        result["total"] = json!(total);
        result["outcome"] = json!(outcome);
        if self.door {
            result["story"] = json!(
                [
                    "Um trinco estala do outro lado. O símbolo continua indecifrável.",
                    "É o sinal da Guilda do Cobre. Ao tocar a porta, você ouve passos se aproximando.",
                    "Você reconhece a marca da Guilda do Cobre gravada na madeira."
                ][tier]
            );
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chances() {
        assert_eq!(modifier(9), -1);
        for (mode, p) in [(0, 60), (1, 84), (-1, 36)] {
            assert_eq!(chance(mode, 9, 0), p * 100);
        }
        assert_eq!(d20(1, 30, 1), "Falha crítica");
        assert_eq!(d20(20, -30, 30), "Sucesso crítico");
        assert_eq!(select(7, 7, 1), 0);
        assert_eq!(select(6, 8, -1), 0);
    }
    #[test]
    fn bands() {
        let mut counts = [0; 3];
        for a in 1..=6 {
            for b in 1..=6 {
                counts[band(a + b)] += 1
            }
        }
        assert_eq!(counts, [15, 15, 6]);
        assert_eq!([6, 7, 9, 10].map(band), [0, 1, 1, 2]);
    }
}
