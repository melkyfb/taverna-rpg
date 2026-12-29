use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode as S},
    routing::{get, post},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, query, query_as, query_scalar};
use std::time::Duration;
use uuid::Uuid as Id;

type Reply = Result<Json<Value>, S>;
fn db(e: sqlx::Error) -> S {
    eprintln!("database: {e}");
    S::INTERNAL_SERVER_ERROR
}
fn owner(h: &HeaderMap) -> Result<Id, S> {
    h.get("x-session")
        .and_then(|v| v.to_str().ok()?.parse().ok())
        .ok_or(S::UNAUTHORIZED)
}
fn view(c: Id, i: Option<Id>, v: i64, config: Option<Value>) -> Json<Value> {
    Json(
        json!({"id":c,"item":i,"config":config,"version":v,"held":false,"sheet":null,"history":[]}),
    )
}
async fn show(State(pool): State<PgPool>, h: HeaderMap, Path(c): Path<Id>) -> Reply {
    let state=query_scalar("select jsonb_build_object('id',m.id,'config',m.config,'item',k.item,'version',m.version,
    'held',k.actor is not null,'sheet',s.body,'history',coalesce(
    (select jsonb_agg(payload order by seq) from events where c=m.id and (kind <> 'scene' or seq > coalesce((select max(seq) from events where c=m.id and kind='reset'),0)) and kind in ('sheet','roll','sealed','scene')),'[]'))
    from campaigns m left join custody k on k.c=m.id left join sheets s on s.c=m.id
    where m.id=$1 and m.owner=$2").bind(c).bind(owner(&h)?).fetch_optional(&pool).await.map_err(db)?.ok_or(S::NOT_FOUND)?;
    Ok(Json(state))
}
async fn replay(State(pool): State<PgPool>, h: HeaderMap, Path(c): Path<Id>) -> Reply {
    let rows:Vec<(i64,String,Value,i32,i64)>=query_as("select seq,kind,payload,schema_version,version from events join campaigns on c=id where c=$1 and owner=$2 order by seq").bind(c).bind(owner(&h)?).fetch_all(&pool).await.map_err(db)?;
    let Some((1, k, initial, 1, v)) = rows.first() else {
        return Err(S::NOT_FOUND);
    };
    if !matches!(k.as_str(), "created" | "configured") || *v != rows.len() as i64 {
        return Err(S::CONFLICT);
    }
    let item = serde_json::from_value(initial["item"].clone()).map_err(|_| S::CONFLICT)?;
    let real = k == "configured";
    let config = real.then(|| initial["config"].clone());
    let mut state = view(c, item, *v, config).0;
    let mut history: Vec<&Value> = vec![];
    for (n, (seq, k, data, s, _)) in rows.iter().enumerate().skip(1) {
        if *seq != n as i64 + 1 || *s != 1 {
            return Err(S::CONFLICT);
        }
        if real && matches!(k.as_str(), "sheet" | "participant" | "narrative_style") {
            campaigns::project(&mut state["config"], k, data)?
        }
        match k.as_str() {
            "reset" if real => history.retain(|v| v.get("scene").is_none()),
            "participant" | "narrative_style" if real => (),
            "sealed" if real && data == &json!({"sealed":true}) => history.push(data),
            "scene" if real && data["scene"].is_object() => {
                if data["journal"]["gold"].is_number() && state["sheet"].is_object() {
                    state["sheet"]["gold"] = data["journal"]["gold"].clone()
                }
                history.push(data)
            }
            "taken" if !real && data == initial && state["held"] == false => {
                state["held"] = json!(true)
            }
            "sheet" | "roll" => {
                if k == "sheet" {
                    state["sheet"] = data["sheet"].clone()
                }
                history.push(data);
            }
            _ => return Err(S::CONFLICT),
        }
    }
    state["history"] = json!(history);
    Ok(Json(state))
}
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Take {
    request_id: Id,
    expected_version: i64,
    item_id: Id,
}
fn receipt(id: Id, s: String) -> Json<Value> {
    Json(json!({"request_id":id,"status":s}))
}
async fn submit(
    State(pool): State<PgPool>,
    h: HeaderMap,
    Path(c): Path<Id>,
    Json(a): Json<Take>,
) -> Result<(S, Json<Value>), S> {
    let hash = Sha256::digest(serde_json::to_vec(&a).unwrap()).to_vec();
    let mut t = pool.begin().await.map_err(db)?;
    query("select id from campaigns where id=$1 and owner=$2 and config is null for update")
        .bind(c)
        .bind(owner(&h)?)
        .fetch_optional(&mut *t)
        .await
        .map_err(db)?
        .ok_or(S::NOT_FOUND)?;
    let id = a.request_id;
    if let Some((s, f)) = query_as::<_, (String, Vec<u8>)>(
        "select status,fingerprint from requests where c=$1 and id=$2",
    )
    .bind(c)
    .bind(id)
    .fetch_optional(&mut *t)
    .await
    .map_err(db)?
    {
        if f != hash {
            return Err(S::CONFLICT);
        }
        return Ok((S::ACCEPTED, receipt(id, s)));
    }
    if commands::blocked(&mut t, c).await? {
        return Err(S::CONFLICT);
    }
    let n=query("insert into requests(c,id,item,expected,fingerprint) select c,$2,id,$4,$5 from items where c=$1 and id=$3").bind(c).bind(id).bind(a.item_id).bind(a.expected_version).bind(hash).execute(&mut *t).await.map_err(db)?.rows_affected();
    if n == 0 {
        return Err(S::NOT_FOUND);
    }
    t.commit().await.map_err(db)?;
    Ok((S::ACCEPTED, receipt(id, "pending".into())))
}
async fn status(State(pool): State<PgPool>, h: HeaderMap, Path((c, id)): Path<(Id, Id)>) -> Reply {
    let s=query_scalar("select status from requests r join campaigns m on m.id=r.c where r.c=$1 and r.id=$2 and owner=$3").bind(c).bind(id).bind(owner(&h)?).fetch_optional(&pool).await.map_err(db)?.ok_or(S::NOT_FOUND)?;
    Ok(receipt(id, s))
}
mod ai;
mod campaigns;
mod commands;
mod worker;
#[tokio::main]
async fn main() {
    let pool = PgPool::connect(&std::env::var("DATABASE_URL").expect("DATABASE_URL"))
        .await
        .unwrap();
    sqlx::raw_sql(include_str!("../schema.sql"))
        .execute(&pool)
        .await
        .unwrap();
    let p = pool.clone();
    tokio::spawn(async move {
        loop {
            match worker::step(&p).await {
                Ok(true) => continue,
                Err(e) => eprintln!("worker: {e}"),
                _ => {}
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    });
    let app = Router::new()
        .merge(ai::routes(&pool).await)
        .route("/api/health", get(|| async { Json(json!({"ready":true})) }))
        .route(
            "/api/campaigns",
            post(campaigns::create).get(campaigns::list),
        )
        .route("/api/campaigns/{c}/manage", post(campaigns::manage))
        .route("/api/campaigns/{c}/open", post(campaigns::opened))
        .route("/api/campaigns/{c}", get(show))
        .route("/api/campaigns/{c}/actions", post(submit))
        .route("/api/campaigns/{c}/requests/{id}", get(status))
        .route("/api/campaigns/{c}/replay", get(replay))
        .route("/api/campaigns/{c}/commands", post(commands::apply))
        .route("/api/campaigns/{c}/preview", post(commands::preview))
        .route("/api/campaigns/{c}/pending", get(commands::pending))
        .fallback_service(tower_http::services::ServeDir::new("web/dist"))
        .with_state(pool);
    let listener =
        tokio::net::TcpListener::bind(std::env::var("BIND").unwrap_or("127.0.0.1:8080".into()))
            .await
            .unwrap();
    axum::serve(listener, app).await.unwrap();
}
