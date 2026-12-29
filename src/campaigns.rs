use super::*;
use serde::{Deserialize, Serialize};
const INVALID: S = S::UNPROCESSABLE_ENTITY;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Person {
    name: String,
    role: String,
}
fn valid(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max && !s.contains('\0')
}
impl Person {
    pub fn normalize(&mut self) -> Result<(), S> {
        self.name = self.name.trim().to_string();
        if !valid(&self.name, 80) || !matches!(self.role.as_str(), "player" | "companion") {
            return Err(INVALID);
        }
        Ok(())
    }
}
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum NarrativeStyle {
    #[default]
    Immersive,
    Balanced,
    Concise,
}

fn explicit_style<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<NarrativeStyle>, D::Error> {
    NarrativeStyle::deserialize(d).map(Some)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Config {
    name: String,
    genre: String,
    tone: String,
    #[serde(
        rename = "narrativeStyle",
        default,
        deserialize_with = "explicit_style",
        skip_serializing_if = "Option::is_none"
    )]
    narrative_style: Option<NarrativeStyle>,
    setting: String,
    premise: String,
    system: String,
    difficulty: String,
    audience: String,
    participants: Vec<Person>,
}
impl Config {
    fn normalize(mut self) -> Result<Value, S> {
        self.name = self.name.trim().to_owned();
        if !valid(&self.name, 80)
            || !valid(&self.genre, 60)
            || !valid(&self.tone, 60)
            || self.setting.chars().count() > 500
            || self.premise.chars().count() > 2000
            || !matches!(self.audience.as_str(), "adulto" | "infantil")
            || !matches!(self.difficulty.as_str(), "fácil" | "normal" | "difícil")
            || !matches!(self.system.as_str(), "D20" | "2D6")
        {
            return Err(INVALID);
        }
        for person in &mut self.participants {
            person.normalize()?
        }
        Ok(json!(self))
    }
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
enum New {
    Demo { request_id: Id },
    Campaign { request_id: Id, config: Box<Config> },
}

pub async fn create(
    State(pool): State<PgPool>,
    h: HeaderMap,
    body: axum::body::Bytes,
) -> Result<(S, Json<Value>), S> {
    let o = owner(&h)?;
    let data: Value = if body.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&body).map_err(|_| INVALID)?
    };
    if data.to_string().contains("\\u0000") {
        return Err(INVALID);
    }
    let (key, config) = if data == json!({}) {
        (Id::new_v4(), None)
    } else {
        match serde_json::from_value::<New>(data.clone()).map_err(|_| INVALID)? {
            New::Demo { request_id } => (request_id, None),
            New::Campaign { request_id, config } => (request_id, Some(config.normalize()?)),
        }
    };
    let mut tx = pool.begin().await.map_err(db)?;
    let c = Id::new_v4();
    let inserted=query("insert into creations(owner,request_id,body,campaign) values($1,$2,$3,$4) on conflict(owner,request_id) do nothing")
 .bind(o).bind(key).bind(&data).bind(c).execute(&mut *tx).await.map_err(db)?;
    if inserted.rows_affected() == 0 {
        let (prev, id): (Value, Id) =
            query_as("select body,campaign from creations where owner=$1 and request_id=$2")
                .bind(o)
                .bind(key)
                .fetch_one(&mut *tx)
                .await
                .map_err(db)?;
        if prev != data {
            return Err(S::CONFLICT);
        }
        tx.commit().await.map_err(db)?;
        return Ok((S::CREATED, show(State(pool), h, Path(id)).await?));
    }
    query("insert into campaigns(id,owner,ruleset,config,opened) values($1,$2,$3,$4,now())")
        .bind(c)
        .bind(o)
        .bind(if config.is_some() {
            "campaign-1"
        } else {
            "demo-1"
        })
        .bind(&config)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    let actor = Id::new_v4();
    let (kind, event, item) = if let Some(ref cfg) = config {
        query("insert into actors(c,id) values($1,$2)")
            .bind(c)
            .bind(actor)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        ("configured", json!({"actor":actor,"config":cfg}), None)
    } else {
        let (r, i) = (Id::new_v4(), Id::new_v4());
        query("insert into rooms values($1,$2)")
            .bind(c)
            .bind(r)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        query("insert into actors values($1,$2,$3)")
            .bind(c)
            .bind(actor)
            .bind(r)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        query("insert into items values($1,$2)")
            .bind(c)
            .bind(i)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        query("insert into custody values($1,$2,$3,null)")
            .bind(c)
            .bind(i)
            .bind(r)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        ("created", json!({"actor":actor,"item":i,"room":r}), Some(i))
    };
    query("insert into events(c,seq,kind,payload) values($1,1,$2,$3)")
        .bind(c)
        .bind(kind)
        .bind(event)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    tx.commit().await.map_err(db)?;
    Ok((S::CREATED, view(c, item, 1, config)))
}

pub async fn list(State(p): State<PgPool>, h: HeaderMap) -> Reply {
    let rows:Vec<Value>=query_scalar("select jsonb_build_object(
 'id',m.id,'name',coalesce(config->>'name','A Chave da Taverna · '||right(m.id::text,8)),
 'demo',config is null,'genre',config->>'genre','system',coalesce(config->>'system',s.body->>'system'),
 'opened',opened,'ready',s.c is not null,
 'snapshot',campaign_snapshot(m),'started',exists(select 1 from scenes where c=m.id),
 'pending',exists(select 1 from rolls where c=m.id and revealed_at is null))
 from campaigns m left join sheets s on s.c=m.id
 where owner=$1 order by opened desc nulls last,m.id").bind(owner(&h)?).fetch_all(&p).await.map_err(db)?;
    Ok(Json(Value::Array(rows)))
}
pub async fn opened(State(p): State<PgPool>, h: HeaderMap, Path(c): Path<Id>) -> Reply {
    let rows = query("update campaigns set opened=clock_timestamp() where id=$1 and owner=$2")
        .bind(c)
        .bind(owner(&h)?)
        .execute(&p)
        .await
        .map_err(db)?;
    if rows.rows_affected() == 0 {
        return Err(S::NOT_FOUND);
    }
    Ok(Json(json!({"ok":true})))
}

// The first local player owns the only active character sheet in this increment.
pub fn project(config: &mut Value, kind: &str, payload: &Value) -> Result<(), S> {
    let people = config["participants"].as_array_mut().ok_or(S::CONFLICT)?;
    match kind {
        "narrative_style" => config["narrativeStyle"] = payload["style"].clone(),
        "participant" => people.push(payload["person"].clone()),
        "sheet" => {
            let name = &payload["sheet"]["name"];
            if let Some(hero) = people.iter_mut().find(|p| p["role"] == "player") {
                hero["name"] = name.clone()
            } else {
                people.push(json!({"name":name,"role":"player"}))
            }
        }
        _ => return Err(S::CONFLICT),
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Management {
    action: String,
    name: String,
    snapshot: Value,
}

pub async fn manage(
    State(p): State<PgPool>,
    h: HeaderMap,
    Path(c): Path<Id>,
    Json(cmd): Json<Management>,
) -> Reply {
    let mut tx = p.begin().await.map_err(db)?;
    let name:String=query_scalar("select coalesce(config->>'name','A Chave da Taverna · '||right(id::text,8)) from campaigns where id=$1 and owner=$2 for update")
        .bind(c).bind(owner(&h)?).fetch_optional(&mut *tx).await.map_err(db)?.ok_or(S::NOT_FOUND)?;
    let valid: bool = query_scalar(
        "select campaign_snapshot(m)=$2
      and not exists(select 1 from scenes where c=m.id and token is not null and expires>now())
      and not exists(select 1 from dossiers where c=m.id and state='running' and expires>now())
      and not exists(select 1 from requests where c=m.id and status='pending')
      from campaigns m where id=$1",
    )
    .bind(c)
    .bind(cmd.snapshot)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    if !valid || name != cmd.name {
        return Err(S::CONFLICT);
    }
    match cmd.action.as_str() {
        "delete" => {
            query("delete from campaigns where id=$1")
                .bind(c)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
        }
        "reset" => {
            query("delete from memories where c=$1")
                .bind(c)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            let result = query("delete from scenes where c=$1")
                .bind(c)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            if result.rows_affected() == 0 {
                return Err(S::CONFLICT);
            }
            query("with changed as (update campaigns set version=version+1 where id=$1 returning version)
          insert into events(c,seq,kind,payload) select $1,version,'reset','{}' from changed")
          .bind(c).execute(&mut *tx).await.map_err(db)?;
        }
        _ => return Err(INVALID),
    }
    tx.commit().await.map_err(db)?;
    Ok(Json(json!({"ok":true})))
}

#[cfg(test)]
#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL"]
async fn history_is_removed_only_with_its_campaign() {
    let pool = PgPool::connect(&std::env::var("TEST_DATABASE_URL").unwrap())
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let schema = format!("fixture_{}", Id::new_v4().simple());
    sqlx::raw_sql(&format!(
        "create schema {schema}; set local search_path to {schema};"
    ))
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::raw_sql(include_str!("../schema.sql"))
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::raw_sql(
        r#"
        insert into campaigns(id,owner) values(gen_random_uuid(),gen_random_uuid());
        insert into events(c,seq,kind,payload) select id,1,'configured','{}' from campaigns;
        do $$ begin
          begin
            delete from events;
            raise exception 'unguarded deletion';
          exception when raise_exception then
            if sqlerrm <> 'append only' then raise; end if;
          end;
          if (select count(*) from events) <> 1 then raise exception 'missing event'; end if;
          delete from campaigns;
          if exists(select from events) then raise exception 'orphaned event'; end if;
        end $$;
    "#,
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.rollback().await.unwrap();
}
