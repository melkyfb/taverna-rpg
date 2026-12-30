mod chunks;
mod continuity;
mod dossier;
mod group;
mod memory;
mod pace;
mod progress;
mod provider;
mod retrieval;
mod scene;
mod story;
mod turn;
mod world;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Operation {
    Connect,
    Generate,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Role {
    Gm,
    Npc,
    Summary,
}
use super::*;
use axum::Extension;
use provider::Config;
use std::sync::Arc;
use std::time::Instant;
type Provider = Arc<Config>;

pub async fn routes(p: &PgPool) -> Router<PgPool> {
    let cfg = Arc::new(Config::read(|k| std::env::var(k).unwrap_or_default()));
    if dossier::recover(p, cfg.clone()).await.is_err() {
        eprintln!("dossie evento=falha_recuperacao");
    }
    Router::new()
        .merge(dossier::routes())
        .merge(scene::routes())
        .route("/api/ai", get(panel))
        .route("/api/ai/tests", post(run))
        .route("/api/ai/tests/{id}", get(lookup))
        .layer(Extension(cfg))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Attempt {
    id: Id,
    revision: Id,
    operation: Operation,
    role: Role,
    confirmed: Option<Role>,
}

async fn expire(pool: &PgPool) -> Result<(), S> {
    query("update ai_attempts set status='interrupted' where expires<clock_timestamp() and status='running'")
 .execute(pool).await.map_err(db)?;
    Ok(())
}

const USED: &str = "select count(*) from ai_attempts where operation='generate' and mode<>'mock'
 and started>=date_trunc('day',clock_timestamp(),'UTC')";
async fn panel(
    State(pool): State<PgPool>,
    h: HeaderMap,
    Extension(cfg): Extension<Provider>,
) -> Reply {
    let who = owner(&h)?;
    expire(&pool).await?;
    let today: Vec<Value> = query_scalar(
        "select jsonb_build_object('operation',operation,'mode',mode,'attempts',count(*),
 'failures',count(*) filter(where status not in ('ok','running')),
 'latency_ms',round(avg(latency_ms)),'input',sum(input_tokens),'output',sum(output_tokens),
 'partial',count(*) filter(where input_tokens is null or output_tokens is null)>0)
 from ai_attempts where owner=$1 and started>=date_trunc('day',now(),'UTC')
 group by operation,mode order by operation,mode",
    )
    .bind(who)
    .fetch_all(&pool)
    .await
    .map_err(db)?;
    let last:Option<Value>=query_scalar("select to_jsonb(a)-'owner'-'revision'-'expires' from ai_attempts a where owner=$1 order by started desc limit 1")
 .bind(who).fetch_optional(&pool).await.map_err(db)?;
    let used: i64 = query_scalar(USED).fetch_one(&pool).await.map_err(db)?;
    let reset: Value = query_scalar("select to_jsonb((now() at time zone 'UTC')::date+1)")
        .fetch_one(&pool)
        .await
        .map_err(db)?;
    Ok(Json(
        json!({"mode":cfg.mode,"revision":cfg.revision,"models":cfg.models,"inherited":cfg.inherited,"error":cfg.error,
 "limit":cfg.limit,"remaining":(cfg.limit as i64-used).max(0),"reset":reset,
 "today":today,"last":last,"timeout":cfg.timeout,"retries":cfg.retries}),
    ))
}
async fn lookup(State(pool): State<PgPool>, h: HeaderMap, Path(id): Path<Id>) -> Reply {
    let who = owner(&h)?;
    expire(&pool).await?;
    receipt(&pool, who, id).await
}
async fn receipt(p: &PgPool, who: Id, id: Id) -> Reply {
    let row=query_scalar("select to_jsonb(a)-'owner'-'revision'-'expires' from ai_attempts a where owner=$1 and id=$2")
 .bind(who).bind(id).fetch_optional(p).await.map_err(db)?.ok_or(S::NOT_FOUND)?;
    Ok(Json(row))
}
async fn run(
    State(pool): State<PgPool>,
    h: HeaderMap,
    Extension(cfg): Extension<Provider>,
    Json(a): Json<Attempt>,
) -> Reply {
    let who = owner(&h)?;
    let role = json!(a.role);
    let op = json!(a.operation);
    // Serialize only reservation and quota checks. No transaction spans an HTTP call.
    let mut t = pool.begin().await.map_err(db)?;
    query("select pg_advisory_xact_lock(72190344)")
        .execute(&mut *t)
        .await
        .map_err(db)?;
    if let Some(prior) =
        query_scalar::<_, Value>("select to_jsonb(a) from ai_attempts a where id=$1")
            .bind(a.id)
            .fetch_optional(&mut *t)
            .await
            .map_err(db)?
    {
        if prior["owner"] != json!(who) {
            return Err(S::NOT_FOUND);
        }
        if prior["revision"] != json!(a.revision)
            || prior["role"] != role
            || prior["operation"] != op
        {
            return Err(S::CONFLICT);
        }
        t.commit().await.map_err(db)?;
        return lookup(State(pool), h, Path(a.id)).await;
    }
    if a.revision != cfg.revision {
        return Err(S::CONFLICT);
    }
    if cfg.error.is_some() {
        return Err(S::SERVICE_UNAVAILABLE);
    }
    if a.operation == Operation::Generate && cfg.mode != "mock" {
        if matches!(cfg.mode, "remote" | "docker") && json!(a.confirmed) != role {
            return Err(S::FORBIDDEN);
        }
        let used: i64 = query_scalar(USED).fetch_one(&mut *t).await.map_err(db)?;
        if used >= cfg.limit as i64 {
            return Err(S::TOO_MANY_REQUESTS);
        }
    }
    let deadline = cfg.timeout
        * (if a.operation == Operation::Connect {
            1 + cfg.retries as u64
        } else {
            1
        })
        + 5;
    query(
        "insert into ai_attempts(id,owner,revision,operation,role,mode,model,expires)
 values($1,$2,$3,$4,$5,$6,$7,clock_timestamp()+make_interval(secs=>$8))",
    )
    .bind(a.id)
    .bind(who)
    .bind(a.revision)
    .bind(op.as_str().unwrap())
    .bind(role.as_str().unwrap())
    .bind(cfg.mode)
    .bind(cfg.model(a.role))
    .bind(deadline as f64)
    .execute(&mut *t)
    .await
    .map_err(db)?;
    t.commit().await.map_err(db)?;

    let start = Instant::now();
    let (status, answer) = match cfg.run(a.operation, a.role).await {
        Ok(answer) if a.operation == Operation::Generate && answer.text.is_none() => {
            ("malformed", answer)
        }
        Ok(answer) => ("ok", answer),
        Err(reason) => (reason, provider::Answer::default()),
    };
    query("update ai_attempts set status=$2,latency_ms=$3,input_tokens=$4,output_tokens=$5 where id=$1 and status='running'")
 .bind(a.id).bind(status).bind(start.elapsed().as_millis() as i64).bind(answer.input).bind(answer.output)
 .execute(&pool).await.map_err(db)?;
    let mut result = receipt(&pool, who, a.id).await?;
    if result.0["status"] == "ok"
        && let Some(text) = answer.text
    {
        result.0["text"] = json!(text)
    }
    Ok(result)
}

#[cfg(test)]
mod tests;
