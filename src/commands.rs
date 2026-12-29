use super::*;
use rand::Rng;
use serde::Deserialize;
use taverna::dice::{Options, Plan, Sheet};
const INVALID: S = S::UNPROCESSABLE_ENTITY;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    version: i64,
    options: Options,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
enum Action {
    #[serde(rename = "narrative_style")]
    NarrativeStyle {
        style: campaigns::NarrativeStyle,
    },
    Participant {
        person: campaigns::Person,
    },
    Sheet {
        sheet: Sheet,
    },
    Quick {
        sides: i32,
    },
    Prepare {
        options: Options,
    },
    Reveal {
        roll: Id,
    },
}

type Tx<'a> = sqlx::Transaction<'a, sqlx::Postgres>;
pub(crate) async fn locked(pool: &PgPool, c: Id, o: Id) -> Result<(Tx<'_>, i64), S> {
    let mut t = pool.begin().await.map_err(db)?;
    let v = query_scalar("select version from campaigns where id=$1 and owner=$2 for update")
        .bind(c)
        .bind(o)
        .fetch_optional(&mut *t)
        .await
        .map_err(db)?
        .ok_or(S::NOT_FOUND)?;
    Ok((t, v))
}
async fn plan(t: &mut Tx<'_>, c: Id, options: &Options) -> Result<Plan, S> {
    let value: Value = query_scalar(
        "select body from sheets join campaigns on id=c where c=$1 and (not $2 or config is null)",
    )
    .bind(c)
    .bind(options.door)
    .fetch_optional(&mut **t)
    .await
    .map_err(db)?
    .ok_or(INVALID)?;
    let sheet: Sheet = serde_json::from_value(value).map_err(|_| INVALID)?;
    Plan::new(&sheet, options).ok_or(INVALID)
}
pub async fn preview(
    State(p): State<PgPool>,
    h: HeaderMap,
    Path(c): Path<Id>,
    Json(a): Json<Preview>,
) -> Reply {
    let (mut t, v) = locked(&p, c, owner(&h)?).await?;
    if a.version != v {
        return Err(S::CONFLICT);
    }
    Ok(Json(plan(&mut t, c, &a.options).await?.public))
}
pub async fn pending(State(p): State<PgPool>, h: HeaderMap, Path(c): Path<Id>) -> Reply {
    let (mut t, _) = locked(&p, c, owner(&h)?).await?;
    let r: Option<(Id, Value)> =
        query_as("select id,plan from rolls where c=$1 and revealed_at is null")
            .bind(c)
            .fetch_optional(&mut *t)
            .await
            .map_err(db)?;
    Ok(Json(r.map_or(
        Value::Null,
        |(id, plan)| json!({"id":id,"plan":plan}),
    )))
}
pub async fn blocked(t: &mut Tx<'_>, c: Id) -> Result<bool, S> {
    query_scalar("select exists(select 1 from rolls where c=$1 and revealed_at is null) or exists(select 1 from dossiers where c=$1 and state='running' and expires>clock_timestamp()) or exists(select 1 from scenes where c=$1 and (game->>'phase' not in ('ready','idle') or game #>> '{journal,pending}' is not null or game #>> '{journal,ending}' is not null or game #>> '{journal,armed}'='true') and not mock)")
        .bind(c)
        .fetch_one(&mut **t)
        .await
        .map_err(db)
}
fn draw(sides: i32) -> i32 {
    rand::thread_rng().gen_range(1..=sides)
}

pub async fn apply(
    State(p): State<PgPool>,
    h: HeaderMap,
    Path(c): Path<Id>,
    Json(body): Json<Value>,
) -> Reply {
    let id: Id = serde_json::from_value(body["id"].clone()).map_err(|_| INVALID)?;
    let (mut t, v) = locked(&p, c, owner(&h)?).await?;
    if let Some((old, r)) =
        query_as::<_, (Value, Value)>("select body,response from commands where c=$1 and id=$2")
            .bind(c)
            .bind(id)
            .fetch_optional(&mut *t)
            .await
            .map_err(db)?
    {
        return if old == body {
            Ok(Json(r))
        } else {
            Err(S::CONFLICT)
        };
    }
    if body["version"].as_i64() != Some(v) {
        return Err(S::CONFLICT);
    }
    let mut data = body.clone();
    let obj = data.as_object_mut().ok_or(INVALID)?;
    obj.remove("id");
    obj.remove("version");
    let action: Action = serde_json::from_value(data).map_err(|_| INVALID)?;
    let mock = matches!(
        std::env::var("AI_MODE").unwrap_or_default().as_str(),
        "" | "mock"
    );
    if mock && query_scalar::<_,bool>("select exists(select 1 from scenes where c=$1 and mock and (game->>'phase' not in ('ready','idle') or game #>> '{journal,pending}' is not null or game #>> '{journal,ending}' is not null or game #>> '{journal,armed}'='true'))").bind(c).fetch_one(&mut *t).await.map_err(db)?{return Err(S::CONFLICT)}
    if !matches!(action, Action::Reveal { .. }) && blocked(&mut t, c).await? {
        return Err(S::CONFLICT);
    }
    let working: bool =
        query_scalar("select exists(select 1 from requests where c=$1 and status='pending')")
            .bind(c)
            .fetch_one(&mut *t)
            .await
            .map_err(db)?;
    if working {
        return Err(S::CONFLICT);
    }
    let config: Option<Value> = query_scalar("select config from campaigns where id=$1")
        .bind(c)
        .fetch_one(&mut *t)
        .await
        .map_err(db)?;
    let (kind, response) = match action {
        Action::NarrativeStyle { style } => {
            if config.is_none() {
                return Err(INVALID);
            }
            ("narrative_style", json!({"style":style}))
        }
        Action::Participant { mut person } => {
            if config.is_none() {
                return Err(INVALID);
            }
            person.normalize()?;
            ("participant", json!({"person":person}))
        }
        Action::Sheet { sheet } => {
            if !sheet.valid() {
                return Err(INVALID);
            }
            if config
                .as_ref()
                .is_some_and(|cfg| cfg["system"] != sheet.system)
            {
                return Err(S::CONFLICT);
            }
            let value = json!(sheet);
            let saved=query("insert into sheets(c,actor,body) select c,id,$2 from actors where c=$1
 on conflict(c) do update set body=excluded.body where sheets.body->>'system'=excluded.body->>'system'")
 .bind(c).bind(&value).execute(&mut *t).await.map_err(db)?;
            if saved.rows_affected() != 1 {
                return Err(S::CONFLICT);
            }
            ("sheet", json!({"sheet":value}))
        }
        Action::Quick { sides } => {
            if ![4, 6, 8, 10, 12, 20, 100].contains(&sides) {
                return Err(INVALID);
            }
            let face = draw(sides);
            let value =
                json!({"id":id,"rules":"quick-1","sides":sides,"faces":[face],"total":face});
            query("insert into rolls values($1,$2,'{}',$3,now())")
                .bind(c)
                .bind(id)
                .bind(&value)
                .execute(&mut *t)
                .await
                .map_err(db)?;
            ("roll", value)
        }
        Action::Prepare { options } => {
            let plan = plan(&mut t, c, &options).await?;
            let mut result = plan.resolve(draw);
            result["id"] = json!(id);
            query("insert into rolls values($1,$2,$3,$4,null)")
                .bind(c)
                .bind(id)
                .bind(&plan.public)
                .bind(result)
                .execute(&mut *t)
                .await
                .map_err(db)?;
            ("pending", json!({"id":id,"plan":plan.public}))
        }
        Action::Reveal { roll } => {
            let result=query_scalar("update rolls set revealed_at=now() where c=$1 and id=$2 and revealed_at is null returning result").bind(c).bind(roll).fetch_optional(&mut *t).await.map_err(db)?.ok_or(S::CONFLICT)?;
            ("roll", result)
        }
    };
    if let Some(mut cfg) =
        config.filter(|_| matches!(kind, "participant" | "sheet" | "narrative_style"))
    {
        campaigns::project(&mut cfg, kind, &response)?;
        query("update campaigns set config=$2 where id=$1")
            .bind(c)
            .bind(cfg)
            .execute(&mut *t)
            .await
            .map_err(db)?;
    }
    query("insert into commands values($1,$2,$3,$4)")
        .bind(c)
        .bind(id)
        .bind(body)
        .bind(&response)
        .execute(&mut *t)
        .await
        .map_err(db)?;
    if kind != "pending" {
        query("insert into events(c,seq,kind,payload,command_id) values($1,$2,$3,$4,$5)")
            .bind(c)
            .bind(v + 1)
            .bind(kind)
            .bind(&response)
            .bind(id)
            .execute(&mut *t)
            .await
            .map_err(db)?;
        query("update campaigns set version=version+1 where id=$1")
            .bind(c)
            .execute(&mut *t)
            .await
            .map_err(db)?;
    }
    t.commit().await.map_err(db)?;
    Ok(Json(response))
}
