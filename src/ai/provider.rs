mod stream;
use super::{Operation, Role};
use reqwest::{Client, Url, header::HeaderValue, redirect::Policy};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
pub struct Prompt<'a> {
    pub text: &'a str,
    pub schema: Option<Value>,
}
impl<'a> From<&'a str> for Prompt<'a> {
    fn from(text: &'a str) -> Self {
        Self { text, schema: None }
    }
}

use uuid::Uuid;

const LOCAL: &str = "http://ollama:11434/v1";
const PROMPT: &str = "Descreva uma taverna em uma única frase curta em português.";
const LIMIT: usize = 256 * 1024;
pub struct Config {
    pub revision: Uuid,
    pub mode: &'static str,
    pub models: [String; 3],
    pub inherited: [bool; 3],
    pub limit: i32,
    pub budget: i32,
    pub cap: u64,
    pub incremental: bool,
    pub auto_continue: bool,
    pub dossier_retries: u32,
    pub scene_cap: u64,
    pub group_cap: u8,
    pub embedding: String,
    pub embed_limit: i64,
    pub scene_budget: i64,
    schema_enabled: AtomicBool,
    pub streaming: bool,
    pub idle: u64,
    pub total: u64,
    pub timeout: u64,
    pub retries: u32,
    pub error: Option<&'static str>,
    adapter: Adapter,
}
enum Adapter {
    Disabled,
    Mock,
    Http {
        client: Client,
        base: String,
        key: String,
    },
}
#[derive(Default)]
pub struct Answer {
    pub truncated: bool,
    pub text: Option<String>,
    pub input: Option<i64>,
    pub output: Option<i64>,
}
type Outcome = Result<Answer, &'static str>;

impl Config {
    pub fn read(get: impl Fn(&str) -> String) -> Self {
        let mut c = Self {
            revision: Uuid::new_v4(),
            mode: "invalid",
            models: Default::default(),
            inherited: [false; 3],
            limit: 0,
            budget: 10,
            cap: 2048,
            incremental: false,
            auto_continue: true,
            dossier_retries: 0,
            scene_cap: 2048,
            group_cap: 4,
            scene_budget: 50,
            embedding: String::new(),
            embed_limit: 50,
            schema_enabled: AtomicBool::new(true),
            streaming: false,
            idle: 180,
            total: 0,
            timeout: 120,
            retries: 0,
            error: None,
            adapter: Adapter::Disabled,
        };
        if let Err(field) = c.configure(get) {
            c.error = Some(field);
            c.models = Default::default()
        }
        c
    }
    fn configure(&mut self, get: impl Fn(&str) -> String) -> Result<(), &'static str> {
        self.mode = match get("AI_MODE").as_str() {
            "" | "mock" => "mock",
            "remote" => "remote",

            "local" => "local",
            _ => return Err("AI_MODE"),
        };
        let number = |field: &'static str, default: u64, min, max| {
            let v = get(field);
            if v.is_empty() {
                return Ok(default);
            }
            v.parse::<u64>()
                .ok()
                .filter(|n| (min..=max).contains(n))
                .ok_or(field)
        };
        self.budget = if get("DOSSIE_DAILY_LIMIT")
            .trim()
            .eq_ignore_ascii_case("unlimited")
        {
            -1
        } else {
            number("DOSSIE_DAILY_LIMIT", 10, 0, 1000000)? as i32
        };
        self.incremental = match get("DOSSIE_GENERATION_MODE").trim() {
            "" | "classic" => false,
            "incremental" => true,
            _ => return Err("DOSSIE_GENERATION_MODE"),
        };
        self.auto_continue = match get("DOSSIE_AUTO_CONTINUE").trim() {
            "" | "true" => true,
            "false" => false,
            _ => return Err("DOSSIE_AUTO_CONTINUE"),
        };
        self.dossier_retries = number("DOSSIE_MAX_RETRIES", 0, 0, 5)? as u32;
        self.cap = number("DOSSIE_MAX_TOKENS", 2048, 1, 16384)?;
        self.scene_cap = number("MESA_MAX_TOKENS", 2048, 1, 16384)?;
        self.group_cap = number("MESA_MAX_CHAMADAS_POR_TURNO", 4, 1, 4)? as u8;
        self.embed_limit = number("EMBEDDING_DAILY_LIMIT", 50, 0, 1_000_000).unwrap_or(0) as i64;
        let model = get("EMBEDDING_MODEL").trim().to_string();
        let secret = get("AI_API_KEY");
        if model.len() <= 200
            && !model.chars().any(char::is_control)
            && (secret.is_empty() || !model.contains(&secret))
        {
            self.embedding = model;
        }
        self.scene_budget = number("MESA_DAILY_LIMIT", 50, 0, 1000000)? as i64;
        self.limit = number("AI_DAILY_TEST_LIMIT", 10, 0, i32::MAX as u64)? as i32;
        self.retries = number("AI_MAX_RETRIES", 0, 0, 3)? as u32;
        self.schema_enabled = AtomicBool::new(match get("DOSSIE_JSON_SCHEMA").trim() {
            "" | "true" => true,
            "false" => false,
            _ => return Err("DOSSIE_JSON_SCHEMA"),
        });
        self.streaming = match get("AI_STREAMING").trim() {
            "" | "false" => false,
            "true" => true,
            _ => return Err("AI_STREAMING"),
        };
        self.idle = number("AI_IDLE_TIMEOUT_SECONDS", 180, 1, 3600)?;
        self.total = number("DOSSIE_TOTAL_TIMEOUT_SECONDS", 0, 0, 31_536_000)?;
        self.timeout = number("AI_TIMEOUT_SECONDS", 120, 1, 3600)?;
        if self.mode == "mock" {
            self.adapter = Adapter::Mock;
            self.models = ["Simulador".into(), "Simulador".into(), "Simulador".into()];
            return Ok(());
        }
        // Only use the bridge for the local loopback target explicitly selected in .env.
        // Switching to remote or mock must never forward another provider's key.
        let mut base = get("AI_BASE_URL").trim_end_matches('/').to_string();
        if self.mode == "local" && !get("AI_DOCKER_ENDPOINT").is_empty() {
            let host_port = get("AI_DOCKER_HOST_PORT")
                .parse::<u16>()
                .map_err(|_| "AI_DOCKER_HOST_PORT")?;
            if host_port == 0 || base != format!("http://127.0.0.1:{host_port}/v1") {
                return Err("AI_BASE_URL");
            }
            self.mode = "docker";
            base = get("AI_DOCKER_ENDPOINT");
        }
        let key = if matches!(self.mode, "remote" | "docker") {
            get("AI_API_KEY")
        } else {
            String::new()
        };
        for (i, field) in ["GM_MODEL", "NPC_MODEL", "SUMMARY_MODEL"]
            .iter()
            .enumerate()
        {
            let mut model = get(field).trim().to_owned();
            if i > 0 && model.is_empty() {
                model = self.models[0].clone();
                self.inherited[i] = true;
            }
            if model.is_empty()
                || model.len() > 200
                || model.chars().any(char::is_control)
                || (!key.is_empty() && model.contains(&key))
            {
                return Err(field);
            }
            self.models[i] = model;
        }

        let base = if self.mode == "local" {
            if !base.is_empty() && base != LOCAL {
                return Err("AI_BASE_URL");
            }
            LOCAL.into()
        } else if self.mode == "docker" {
            // The Compose bridge has one trusted DNS alias. Never forward a key to a free-form HTTP URL.
            let port = base
                .strip_prefix("http://taverna-ia.invalid:")
                .and_then(|s| s.strip_suffix("/v1"))
                .and_then(|s| s.parse::<u16>().ok())
                .filter(|n| *n > 0)
                .ok_or("AI_BASE_URL")?;
            if HeaderValue::from_str(&key).is_err() {
                return Err("AI_API_KEY");
            }
            format!("http://taverna-ia.invalid:{port}/v1")
        } else {
            let url = Url::parse(&base).map_err(|_| "AI_BASE_URL")?;
            if url.scheme() != "https"
                || url.host().is_none()
                || !url.username().is_empty()
                || url.password().is_some()
                || url.query().is_some()
                || url.fragment().is_some()
                || base.contains('@')
            {
                return Err("AI_BASE_URL");
            }
            if key.trim().is_empty() || HeaderValue::from_str(&key).is_err() {
                return Err("AI_API_KEY");
            }
            url.as_str().trim_end_matches('/').to_owned()
        };
        let client = Client::builder()
            .redirect(Policy::none())
            .retry(reqwest::retry::never())
            .no_proxy()
            .build()
            .map_err(|_| "AI_MODE")?;
        self.adapter = Adapter::Http { client, base, key };
        Ok(())
    }
    pub fn model(&self, role: Role) -> &str {
        &self.models[role as usize]
    }
    pub async fn run(&self, op: Operation, role: Role) -> Outcome {
        let model = self.model(role);
        let attempts = if op == Operation::Connect {
            self.retries
        } else {
            0
        };
        for attempt in 0..=attempts {
            let result = self
                .adapter
                .invoke(op, model, PROMPT.into(), 64, self.timeout, None)
                .await;
            if attempt == attempts
                || !matches!(
                    result,
                    Err("unavailable" | "timeout" | "upstream_timeout" | "rate_limited")
                )
            {
                return result;
            }
            tokio::time::sleep(Duration::from_millis(250 << attempt)).await;
        }
        unreachable!()
    }
}
fn failure(e: reqwest::Error) -> &'static str {
    if e.is_timeout() {
        "timeout"
    } else {
        "unavailable"
    }
}
fn tokens(v: &Value) -> Option<i64> {
    v.as_i64().filter(|n| *n >= 0)
}
impl Adapter {
    async fn invoke(
        &self,
        op: Operation,
        model: &str,
        message: Prompt<'_>,
        cap: u64,
        timeout: u64,
        stream: Option<stream::Stream<'_>>,
    ) -> Outcome {
        let (client, base, key) = match self {
            Self::Disabled => return Err("invalid"),
            Self::Mock => {
                return Ok(Answer {
                    text: (op == Operation::Generate)
                        .then(|| "A luz do fogo dança nas mesas de carvalho da taverna.".into()),
                    ..Default::default()
                });
            }
            Self::Http { client, base, key } => (client, base, key),
        };
        let prompt = message.text;
        let connection = op == Operation::Connect;
        let mut request = if connection {
            client.get(format!("{base}/models"))
        } else {
            let mut body = json!({"model":model,"stream":stream.is_some(),"max_tokens":cap,"messages":[{"role":"user","content":prompt}]});
            if let Some(schema) = &message.schema {
                body["response_format"] = schema.clone();
            }
            client.post(format!("{base}/chat/completions")).json(&body)
        };
        if !key.is_empty() {
            request = request.bearer_auth(key);
        }
        let deadline = tokio::time::Instant::now() + Duration::from_secs(timeout);
        if stream.is_none() {
            request = request.timeout(Duration::from_secs(timeout));
        }
        let mut response = tokio::time::timeout_at(deadline, request.send())
            .await
            .map_err(|_| "timeout")?
            .map_err(failure)?;
        match response.status().as_u16() {
            200..=299 => {}
            400 | 422 if message.schema.is_some() => {
                // Never log or persist a provider error body. Other client errors are terminal.
                let mut bytes = Vec::new();
                while let Some(chunk) = tokio::time::timeout_at(deadline, response.chunk())
                    .await
                    .map_err(|_| "timeout")?
                    .map_err(failure)?
                {
                    if bytes.len() + chunk.len() > 16384 {
                        return Err("refused");
                    }
                    bytes.extend_from_slice(&chunk);
                }
                let detail = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
                if [
                    "response_format",
                    "json_schema",
                    "json schema",
                    "structured output",
                ]
                .iter()
                .any(|key| detail.contains(key))
                {
                    return Err("schema_refused");
                }
                return Err("refused");
            }
            401 | 403 => return Err("auth"),
            404 | 405 | 501 if connection => return Err("unsupported"),
            404 => return Err("missing"),
            408 | 504 => return Err("upstream_timeout"),
            429 => return Err("rate_limited"),
            502 if prompt != PROMPT => return Err("gateway"),
            500..=599 => return Err("unavailable"),
            _ => return Err("refused"),
        }
        let data: Value = if let Some(reader) = stream {
            reader.read(response, deadline).await?
        } else {
            let mut bytes = vec![];
            while let Some(chunk) = response.chunk().await.map_err(failure)? {
                if bytes.len() + chunk.len() > LIMIT {
                    return Err("oversize");
                }
                bytes.extend_from_slice(&chunk)
            }
            serde_json::from_slice(&bytes).map_err(|_| "malformed")?
        };
        if connection {
            let list = data["data"].as_array().ok_or("malformed")?;
            if !list.iter().any(|v| v["id"] == model) {
                return Err("missing");
            }
            return Ok(Answer::default());
        }
        let text = data
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty() && (key.is_empty() || !s.contains(key)) && !s.contains(base));
        // A provider may count reasoning tokens without producing visible text.
        Ok(Answer {
            truncated: matches!(
                data["choices"][0]["finish_reason"].as_str(),
                Some("length" | "max_tokens")
            ),
            text: text.map(|s| {
                if prompt == PROMPT {
                    s.chars().take(512).collect()
                } else {
                    s.to_owned()
                }
            }),
            input: tokens(&data["usage"]["prompt_tokens"]),
            output: tokens(&data["usage"]["completion_tokens"]),
        })
    }
}
impl Config {
    pub fn destination(&self) -> Vec<u8> {
        use sha2::{Digest, Sha256};
        let base = match &self.adapter {
            Adapter::Http { base, .. } => base.as_str(),
            _ => "",
        };
        Sha256::digest(json!([self.mode, self.models[0], base]).to_string()).to_vec()
    }
    pub async fn narrate(&self, prompt: &str, talk: bool, cap: u64) -> Outcome {
        self.adapter
            .invoke(
                Operation::Generate,
                &self.models[usize::from(talk)],
                prompt.into(),
                self.scene_cap.min(cap),
                self.timeout,
                None,
            )
            .await
    }
    pub fn vector_key(&self) -> Vec<u8> {
        use sha2::{Digest, Sha256};
        Sha256::new()
            .chain_update(self.destination())
            .chain_update(self.embedding.as_bytes())
            .finalize()
            .to_vec()
    }
    pub async fn embed(&self, input: &[String]) -> Option<Vec<Vec<f32>>> {
        let Adapter::Http { client, base, key } = &self.adapter else {
            return None;
        };
        if self.embedding.is_empty() || input.len() > 9 {
            return None;
        }
        let mut req = client
            .post(format!("{base}/embeddings"))
            .timeout(Duration::from_secs(3))
            .json(&json!({"model":self.embedding,"input":input}));
        if !key.is_empty() {
            req = req.bearer_auth(key)
        }
        let mut response = req.send().await.ok()?.error_for_status().ok()?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.ok()? {
            if bytes.len() + chunk.len() > 2 * 1024 * 1024 {
                return None;
            }
            bytes.extend_from_slice(&chunk)
        }
        let data: Value = serde_json::from_slice(&bytes).ok()?;
        let rows = data["data"].as_array()?;
        if rows.len() != input.len() {
            return None;
        }
        let mut result = vec![vec![]; input.len()];
        let mut dims = None;
        for row in rows {
            let index = usize::try_from(row["index"].as_u64()?).ok()?;
            let dst = result.get_mut(index)?;
            if !dst.is_empty() {
                return None;
            }
            let v: Vec<f32> = serde_json::from_value(row["embedding"].clone()).ok()?;
            let norm = v.iter().map(|n| n * n).sum::<f32>();
            if v.len() > 8192
                || !norm.is_finite()
                || norm <= 0.
                || dims.replace(v.len()).is_some_and(|d| d != v.len())
            {
                return None;
            }
            *dst = v;
        }
        Some(result)
    }
    pub async fn dossier(
        &self,
        mut prompt: Prompt<'_>,
        timeout: u64,
        activity: &AtomicU64,
    ) -> Outcome {
        if !self.schema_enabled.load(Ordering::Relaxed) {
            prompt.schema = None;
        }
        let stream = self.streaming.then_some(stream::Stream {
            idle: self.idle,
            activity,
        });
        let result = self
            .adapter
            .invoke(
                Operation::Generate,
                &self.models[0],
                prompt,
                self.cap,
                timeout,
                stream,
            )
            .await;
        if matches!(result, Err("schema_refused")) {
            self.schema_enabled.store(false, Ordering::Relaxed);
        }
        result
    }
}

#[cfg(test)]
pub(super) fn fixture(base: &str) -> Config {
    let mut cfg = Config::read(|k| {
        match k {
            "AI_MODE" => "remote",
            "AI_API_KEY" => "sentinel_private4",
            "GM_MODEL" => "mestre",
            "NPC_MODEL" => "ator",
            "AI_DAILY_TEST_LIMIT" => "1",
            "AI_TIMEOUT_SECONDS" => "1",
            "AI_MAX_RETRIES" => "1",
            "AI_BASE_URL" => "https://example.invalid/v1",
            _ => "",
        }
        .into()
    });
    if let Adapter::Http { base: address, .. } = &mut cfg.adapter {
        *address = base.into()
    } else {
        panic!("fixture")
    }
    cfg
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bridge_keeps_remote_credentials_on_remote_endpoint() {
        let cfg = Config::read(|k| {
            match k {
                "AI_MODE" => "remote",
                "AI_BASE_URL" => "https://example.invalid/v1",
                "GM_MODEL" => "mestre",
                "AI_API_KEY" => "secret",
                "AI_DOCKER_ENDPOINT" => "http://taverna-ia.invalid:3001/v1",
                "AI_DOCKER_HOST_PORT" => "3001",
                _ => "",
            }
            .into()
        });
        assert!(matches!(cfg.adapter,Adapter::Http{base,..} if base=="https://example.invalid/v1"));
    }

    #[test]
    fn docker_endpoint() {
        let config = |addr: &str| {
            Config::read(|k| {
                match k {
                    "AI_MODE" => "local",
                    "AI_DOCKER_HOST_PORT" => "3001",
                    "AI_BASE_URL" => "http://127.0.0.1:3001/v1",
                    "GM_MODEL" => "mestre",
                    "AI_API_KEY" => "secret",
                    "AI_DOCKER_ENDPOINT" => addr,
                    _ => "",
                }
                .into()
            })
        };
        let c = config("http://taverna-ia.invalid:8000/v1");
        assert_eq!(c.error, None);
        assert!(matches!(c.adapter,Adapter::Http{key,..} if key=="secret"));
        for url in [
            "http://127.0.0.1:3001/v1",
            "http://taverna-ia.invalid.evil:123/v1",
            "http://taverna-ia.invalid:80/v1?q",
            "http://example.org:80/v1",
            "http://taverna-ia.invalid:0/v1",
        ] {
            assert_eq!(config(url).error, Some("AI_BASE_URL"));
        }
    }
    #[test]
    fn config_limits() {
        assert_eq!(Config::read(|_| String::new()).mode, "mock");
        let local = |url: &str| {
            Config::read(|k| {
                match k {
                    "AI_MODE" => "local",
                    "GM_MODEL" => "local-model",
                    "AI_BASE_URL" => url,
                    _ => "",
                }
                .into()
            })
        };
        assert!(local("").error.is_none());
        assert_eq!(
            local("https://example.invalid/v1").error,
            Some("AI_BASE_URL")
        );
        for (field, value) in [
            ("AI_TIMEOUT_SECONDS", "3601"),
            ("AI_STREAMING", "invalid"),
            ("DOSSIE_JSON_SCHEMA", "yes"),
            ("AI_IDLE_TIMEOUT_SECONDS", "0"),
            ("DOSSIE_TOTAL_TIMEOUT_SECONDS", "-1"),
            ("AI_DAILY_TEST_LIMIT", "-1"),
            ("AI_MAX_RETRIES", "4"),
        ] {
            assert_eq!(
                Config::read(|k| if k == field {
                    value.to_string()
                } else {
                    String::new()
                })
                .error,
                Some(field)
            );
        }
        for url in [
            "http://api.example.org/v1",
            "https://x:y@example.org/v1",
            "https://example.org/v1?a=b",
            "https://example.org/#secret",
        ] {
            let cfg = Config::read(|k| {
                match k {
                    "AI_MODE" => "remote",
                    "GM_MODEL" => "model",
                    "AI_API_KEY" => "secret",
                    "AI_BASE_URL" => url,
                    _ => "",
                }
                .into()
            });
            assert_eq!(cfg.error, Some("AI_BASE_URL"))
        }
    }
}

#[test]
fn group_config() {
    let key = "MESA_MAX_CHAMADAS_POR_TURNO";
    let cfg = |value: &str| {
        Config::read(|k| {
            if k == key {
                value.into()
            } else {
                String::new()
            }
        })
    };
    assert_eq!(cfg("").group_cap, 4);
    assert_eq!(cfg("1").group_cap, 1);
    for bad in ["0", "5"] {
        assert_eq!(cfg(bad).error, Some(key));
    }
}
