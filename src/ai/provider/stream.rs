use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::time::{Instant, timeout_at};

pub(super) struct Stream<'a> {
    pub idle: u64,
    pub activity: &'a AtomicU64,
}
impl Stream<'_> {
    pub async fn read(
        self,
        mut response: reqwest::Response,
        mut deadline: Instant,
    ) -> Result<Value, &'static str> {
        let mut line = Vec::new();
        let mut content = String::new();
        let mut finish = Value::Null;
        let mut usage = Value::Null;
        let mut size = 0;
        let mut active = false;
        let sse = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with("text/event-stream"));
        let mut plain = Vec::new();
        'body: loop {
            let chunk = timeout_at(deadline, response.chunk())
                .await
                .map_err(|_| if active { "idle_timeout" } else { "timeout" })?
                .map_err(failure)?;
            let Some(chunk) = chunk else {
                if !plain.is_empty() {
                    return serde_json::from_slice(&plain).map_err(|_| "malformed");
                }
                if finish.is_null() {
                    return Err("truncated");
                }
                break;
            };
            size += chunk.len();
            if size > 8 * 1024 * 1024 {
                return Err("oversize");
            }
            // Some compatible endpoints return a regular JSON completion even with stream=true.
            if !sse
                && (!plain.is_empty()
                    || (line.is_empty()
                        && !active
                        && chunk.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{')))
            {
                if size > LIMIT {
                    return Err("oversize");
                }
                plain.extend_from_slice(&chunk);
                continue;
            }
            for &b in &chunk {
                if b != b'\n' {
                    if line.len() > LIMIT {
                        return Err("oversize");
                    }
                    line.push(b);
                    continue;
                }
                let raw = std::mem::take(&mut line);
                let Some(data) = std::str::from_utf8(&raw)
                    .map_err(|_| "malformed")?
                    .strip_prefix("data:")
                else {
                    continue;
                };
                let data = data.trim();
                if data == "[DONE]" {
                    break 'body;
                }
                if data.is_empty() {
                    continue;
                }
                let event: Value = serde_json::from_str(data).map_err(|_| "malformed")?;
                if event.get("error").is_some_and(|v| !v.is_null()) {
                    return Err("stream_error");
                }
                if event["usage"].is_object() {
                    usage = event["usage"].clone()
                }
                let choice = &event["choices"][0];
                let delta = &choice["delta"];
                if ["content", "reasoning_content", "reasoning"]
                    .iter()
                    .any(|k| delta[*k].as_str().is_some_and(|t| !t.is_empty()))
                {
                    active = true;
                    self.activity.fetch_add(1, Ordering::Relaxed);
                    deadline = Instant::now() + Duration::from_secs(self.idle);
                }
                if let Some(text) = delta["content"].as_str() {
                    content.push_str(text);
                    if content.len() > LIMIT {
                        return Err("oversize");
                    }
                }
                if choice["finish_reason"].is_string() {
                    finish = choice["finish_reason"].clone()
                }
            }
        }
        Ok(
            json!({"choices":[{"message":{"content":content},"finish_reason":finish}],"usage":usage}),
        )
    }
}
