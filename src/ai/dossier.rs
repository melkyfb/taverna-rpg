use super::*;
type Tx<'a> = sqlx::Transaction<'a, sqlx::Postgres>;
const CONFLICT: S = S::CONFLICT;
const INVALID: S = S::UNPROCESSABLE_ENTITY;
fn private(_: sqlx::Error) -> S {
    S::INTERNAL_SERVER_ERROR
}
pub fn routes() -> Router<PgPool> {
    Router::new()
        .route("/api/campaigns/{c}/dossier", get(status).post(start))
        .route("/api/campaigns/{c}/dossier/shield", post(shield))
}
const USED: &str =
    "select count(*) from dossier_usage where started>=date_trunc('day',clock_timestamp(),'UTC')";
async fn inspect(t: &mut Tx<'_>, c: Id, v: i64, cfg: &Config) -> Result<(Value, Value), S> {
    let input:Value=query_scalar("select jsonb_build_object('campaign',config,'hero',jsonb_build_object('name',body->'name','role',body->'role','skills',body->'skills')) from campaigns join sheets on id=c where c=$1 and config is not null").bind(c).fetch_optional(&mut **t).await.map_err(private)?.ok_or(CONFLICT)?;
    query("update dossiers set state='paused',failure='interrupted' where c=$1 and state='running' and (expires<=clock_timestamp() or revision<>$2)").bind(c).bind(cfg.revision).execute(&mut **t).await.map_err(private)?;
    let mock = cfg.mode == "mock";
    let row:Option<Value>=query_scalar("select jsonb_build_object('state',state,'done',jsonb_array_length(parts),'failure',failure,'repair',repair,'batch',batch,'changed',input<>$3 or destination<>$4,'mock',mock) from dossiers where c=$1 and (mock=$2 or state='ready') order by mock limit 1 for update").bind(c).bind(mock).bind(&input).bind(cfg.destination()).fetch_optional(&mut **t).await.map_err(private)?;
    let mut s = row.unwrap_or(json!({"state":"idle","done":0}));
    if s["state"] == "ready" || s["state"] == "preview" {
        s["done"] = json!(6)
    }
    s["action"] = json!(match s["state"].as_str() {
        Some("idle") => "start",
        Some("paused") if s["changed"] == true => "restart",
        Some("paused") if s["repair"].is_number() => "repair",
        Some("paused") => "resume",
        _ => "",
    });
    let used: i64 = query_scalar(USED)
        .fetch_one(&mut **t)
        .await
        .map_err(private)?;
    s["usage"]=query_scalar("select jsonb_build_object('tokens',coalesce(sum(coalesce(input,0)::numeric+coalesce(output,0)),0),'partial',count(*) filter(where input is null or output is null)>0) from dossier_usage where c=$1").bind(c).fetch_one(&mut **t).await.map_err(private)?;
    s["remaining"] = json!((cfg.budget >= 0).then(|| (cfg.budget as i64 - used).max(0)));
    if s["failure"] == "quota" && s["remaining"] != 0 {
        s["failure"] = json!("quota_restored");
    }
    s["child"] = json!(input["campaign"]["audience"] == "infantil");
    s["version"] = json!(v);
    s["revision"] = json!(cfg.revision);
    s["mode"] = json!(cfg.mode);
    s["model"] = json!(cfg.models[0]);
    s["error"] = json!(cfg.error);
    s["timeout"] = json!(
        if (s["failure"] == "timeout" || s["failure"] == "quota_restored")
            && s["action"] == "resume"
        {
            cfg.timeout * 2
        } else {
            cfg.timeout
        }
    );
    s["cap"] = json!(cfg.cap);
    Ok((input, s))
}
async fn status(
    State(p): State<PgPool>,
    h: HeaderMap,
    Path(c): Path<Id>,
    Extension(cfg): Extension<Provider>,
) -> Reply {
    let (mut t, v) = commands::locked(&p, c, owner(&h)?).await?;
    let (_, s) = inspect(&mut t, c, v, &cfg).await?;
    t.commit().await.map_err(private)?;
    Ok(Json(s))
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Request {
    id: Id,
    version: i64,
    revision: Id,
    action: String,
    confirmed: bool,
    batch: Option<Id>,
}
async fn start(
    State(p): State<PgPool>,
    h: HeaderMap,
    Path(c): Path<Id>,
    Extension(cfg): Extension<Provider>,
    Json(a): Json<Request>,
) -> Reply {
    let who = owner(&h)?;
    let (mut t, v) = commands::locked(&p, c, who).await?;
    let (input, mut s) = inspect(&mut t, c, v, &cfg).await?;
    let old: Option<Value> = query_scalar("select body from dossier_requests where c=$1 and id=$2")
        .bind(c)
        .bind(a.id)
        .fetch_optional(&mut *t)
        .await
        .map_err(private)?;
    if let Some(body) = old {
        if body != json!(a) {
            return Err(CONFLICT);
        }
        t.commit().await.map_err(private)?;
        return Ok(Json(s));
    }
    if !a.confirmed
        || cfg.error.is_some()
        || a.version != v
        || a.revision != cfg.revision
        || a.action.is_empty()
        || a.action != s["action"]
        || json!(a.batch) != s["batch"]
        || commands::blocked(&mut t, c).await?
    {
        return Err(CONFLICT);
    }
    if query_scalar::<_,bool>("select exists(select 1 from ai_attempts where owner=$1 and status='running' and expires>clock_timestamp())").bind(who).fetch_one(&mut *t).await.map_err(private)?{return Err(CONFLICT)}
    let keep = match a.action.as_str() {
        "resume" => s["done"].as_i64(),
        "repair" => s["repair"].as_i64(),
        _ => None,
    }
    .unwrap_or(0);
    let mock = cfg.mode == "mock";
    let lease = Id::new_v4();
    query("insert into dossier_requests values($1,$2,$3)")
        .bind(c)
        .bind(a.id)
        .bind(json!(a))
        .execute(&mut *t)
        .await
        .map_err(private)?;
    query("insert into dossiers(c,mock,version,input,destination,revision,model,state,lease,expires,batch)
 values($1,$2,$3,$4,$5,$6,$7,'running',$8,clock_timestamp()+interval '30 seconds',$10)
 on conflict(c,mock) do update set batch=$10,version=$3,input=$4,destination=$5,revision=$6,model=$7,state='running',lease=$8,expires=excluded.expires,failure=null,repair=null,
 parts=coalesce((select jsonb_agg(value order by n) from jsonb_array_elements(dossiers.parts) with ordinality as p(value,n) where n<=$9),'[]')")
 .bind(c).bind(mock).bind(v).bind(&input).bind(cfg.destination()).bind(cfg.revision).bind(&cfg.models[0]).bind(lease).bind(keep).bind(a.id).execute(&mut *t).await.map_err(private)?;
    t.commit().await.map_err(private)?;
    let timeout = s["timeout"].as_u64().unwrap();
    tokio::spawn(async move {
        let _ = work(&p, c, who, &cfg, lease, timeout).await;
    });
    s["state"] = json!("running");
    s["batch"] = json!(a.id);
    s["done"] = json!(keep);
    s["action"] = json!("");
    s["failure"] = Value::Null;
    Ok(Json(s))
}
async fn pause(
    t: &mut Tx<'_>,
    c: Id,
    token: Id,
    reason: &str,
    repair: Option<i32>,
) -> Result<(), S> {
    query("update dossiers set state='paused',failure=$3,repair=$4 where c=$1 and lease=$2 and state='running'").bind(c).bind(token).bind(reason).bind(repair).execute(&mut **t).await.map_err(private)?;
    Ok(())
}
async fn work(
    p: &PgPool,
    c: Id,
    who: Id,
    cfg: &Config,
    mut lease: Id,
    timeout: u64,
) -> Result<(), S> {
    let mock = cfg.mode == "mock";
    loop {
        let (mut t, v) = commands::locked(p, c, who).await?;
        let (input,parts):(Value,Value)=query_as("select input,parts from dossiers where c=$1 and lease=$2 and state='running' and version=$3 and revision=$4 and expires>clock_timestamp() for update").bind(c).bind(lease).bind(v).bind(cfg.revision).fetch_optional(&mut *t).await.map_err(private)?.ok_or(CONFLICT)?;
        let parts = parts.as_array().ok_or(CONFLICT)?;
        let i = parts.len();
        let child = input["campaign"]["audience"] == "infantil";
        if i >= 5 {
            if let Err(bad) = story::check(parts, child) {
                pause(&mut t, c, lease, "invalid", Some(bad as i32)).await?;
            } else {
                if !mock {
                    query("insert into events(c,seq,kind,payload) values($1,$2,'sealed','{\"sealed\":true}')").bind(c).bind(v+1).execute(&mut *t).await.map_err(private)?;
                    query("update campaigns set version=version+1 where id=$1")
                        .bind(c)
                        .execute(&mut *t)
                        .await
                        .map_err(private)?;
                }
                query("update dossiers set state=$3 where c=$1 and lease=$2")
                    .bind(c)
                    .bind(lease)
                    .bind(if mock { "preview" } else { "ready" })
                    .execute(&mut *t)
                    .await
                    .map_err(private)?;
            }
            return t.commit().await.map_err(private);
        }
        let token = Id::new_v4();
        if !mock {
            query("select pg_advisory_xact_lock(67851291)")
                .execute(&mut *t)
                .await
                .map_err(private)?;
            if cfg.budget >= 0
                && query_scalar::<_, i64>(USED)
                    .fetch_one(&mut *t)
                    .await
                    .map_err(private)?
                    >= cfg.budget as i64
            {
                pause(&mut t, c, lease, "quota", None).await?;
                return t.commit().await.map_err(private);
            }
            query("insert into dossier_usage(token,c,step) values($1,$2,$3)")
                .bind(token)
                .bind(c)
                .bind(i as i32 + 1)
                .execute(&mut *t)
                .await
                .map_err(private)?;
        }
        query("update dossiers set lease=$3,expires=clock_timestamp()+make_interval(secs=>$4) where c=$1 and lease=$2").bind(c).bind(lease).bind(token).bind(timeout as f64+5.).execute(&mut *t).await.map_err(private)?;
        t.commit().await.map_err(private)?;
        lease = token;
        let mut usage = (None, None);
        let result = if mock {
            Ok(story::sample(child)[i].take())
        } else {
            let prompt = story::prompt(&input, parts);
            let answer = if timeout > cfg.timeout {
                cfg.generate_long(&prompt, timeout).await
            } else {
                cfg.generate(&prompt).await
            };
            answer.and_then(|a| {
                usage = (a.input, a.output);
                a.text
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .ok_or("malformed")
            })
        }
        .and_then(|v| {
            if story::valid(i, &v, child) {
                Ok(v)
            } else {
                Err("invalid")
            }
        });
        let (mut t, current) = commands::locked(p, c, who).await?;
        if !mock {
            query("update dossier_usage set input=$2,output=$3 where token=$1")
                .bind(token)
                .bind(usage.0)
                .bind(usage.1)
                .execute(&mut *t)
                .await
                .map_err(private)?;
        }
        let active:bool=query_scalar("select exists(select 1 from dossiers where c=$1 and state='running' and lease=$2 and expires>clock_timestamp())").bind(c).bind(token).fetch_one(&mut *t).await.map_err(private)?;
        if !active || v != current {
            return t.commit().await.map_err(private);
        }
        match result {
            Ok(part) => {
                query("update dossiers set parts=parts||$3,expires=clock_timestamp()+interval '30 seconds' where c=$1 and lease=$2").bind(c).bind(token).bind(json!([part])).execute(&mut *t).await.map_err(private)?;
            }
            Err(reason) => {
                pause(&mut t, c, token, reason, None).await?;
                return t.commit().await.map_err(private);
            }
        }
        t.commit().await.map_err(private)?;
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Access {
    batch: Id,
    confirmed: bool,
    serial: Option<i64>,
    changes: Option<[Value; 3]>,
}
async fn shield(
    State(p): State<PgPool>,
    h: HeaderMap,
    Path(c): Path<Id>,
    Extension(cfg): Extension<Provider>,
    Json(a): Json<Access>,
) -> Reply {
    if !a.confirmed {
        return Err(S::FORBIDDEN);
    }
    let (mut t, _) = commands::locked(&p, c, owner(&h)?).await?;
    let(mock,mut serial,mut parts,child):(bool,i64,Value,bool)=query_as("select mock,serial,parts,input->'campaign'->>'audience'='infantil' from dossiers where c=$1 and batch=$3 and (state='ready' or ($2 and state='preview')) order by mock limit 1 for update").bind(c).bind(cfg.mode=="mock").bind(a.batch).fetch_optional(&mut *t).await.map_err(private)?.ok_or(CONFLICT)?;
    if let Some(changes) = a.changes {
        if a.serial != Some(serial) {
            return Err(CONFLICT);
        }
        for (i, x) in changes.into_iter().enumerate() {
            parts[i + 1] = x;
        }
        story::check(parts.as_array().ok_or(INVALID)?, child).map_err(|_| INVALID)?;
        query("insert into dossier_edits(c,mock,serial,parts) select c,mock,serial,parts from dossiers where c=$1 and mock=$2").bind(c).bind(mock).execute(&mut *t).await.map_err(private)?;
        query("update dossiers set parts=$3,serial=serial+1 where c=$1 and mock=$2")
            .bind(c)
            .bind(mock)
            .bind(&parts)
            .execute(&mut *t)
            .await
            .map_err(private)?;
        serial += 1;
    }
    let audit:Option<Value>=query_scalar("select jsonb_build_object('segment',game->'clock','history',game->'audit','criteria',game->'book'->1) from scenes where c=$1 and mock=$2").bind(c).bind(mock).fetch_optional(&mut *t).await.map_err(private)?;
    t.commit().await.map_err(private)?;
    Ok(Json(
        json!({"parts":parts,"serial":serial,"child":child,"audit":audit}),
    ))
}
