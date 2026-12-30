use super::scene::{Game, Tx, private};
use super::*;
const USED: &str =
    "select count(*) from embedding_usage where started>=date_trunc('day',clock_timestamp(),'UTC')";
const AVAILABLE: &str = "select to_regtype('vector') is not null";
fn eligible(cfg: &Config, g: &Value) -> bool {
    cfg.mode != "mock" && !cfg.embedding.is_empty() && g["child"] != true
}
pub(super) async fn status(t: &mut Tx<'_>, cfg: &Config, g: &Value) -> Result<Value, S> {
    let used: i64 = query_scalar(USED)
        .fetch_one(&mut **t)
        .await
        .map_err(private)?;
    let available = eligible(cfg, g)
        && query_scalar::<_, bool>(AVAILABLE)
            .fetch_one(&mut **t)
            .await
            .map_err(private)?;
    Ok(
        json!({"available":available,"model":cfg.embedding,"remaining":(cfg.embed_limit-used).max(0),"last":g["retrieval"]}),
    )
}
struct Scope<'a> {
    c: Id,
    mock: bool,
    serial: i64,
    audience: i32,
    query: &'a str,
    key: Vec<u8>,
}
impl Scope<'_> {
    async fn semantic(&self, p: &PgPool, cfg: &Config, token: Id) -> Option<Vec<i64>> {
        if self.query.is_empty() || !query_scalar::<_, bool>(AVAILABLE).fetch_one(p).await.ok()? {
            return None;
        }
        let rows: Vec<(i64, String)> = query_as(
            "with allowed as materialized (
 select m.id,m.body,m.document from memories m where c=$1 and mock=$2 and serial=$3 and audience=$4
 and not exists(select from memory_vectors v where v.source=m.id and provider=$5)),
 best as (select id from allowed where document @@ plainto_tsquery('portuguese',$6)
 order by ts_rank(document,plainto_tsquery('portuguese',$6)) desc,id limit 4)
 select id,body from allowed order by (id in(select id from best)) desc,id limit 8",
        )
        .bind(self.c)
        .bind(self.mock)
        .bind(self.serial)
        .bind(self.audience)
        .bind(&self.key)
        .bind(self.query)
        .fetch_all(p)
        .await
        .ok()?;
        let mut t = p.begin().await.ok()?;
        query("select pg_advisory_xact_lock(67851293)")
            .execute(&mut *t)
            .await
            .ok()?;
        if query_scalar::<_, i64>(USED).fetch_one(&mut *t).await.ok()? >= cfg.embed_limit {
            return None;
        }
        query("insert into embedding_usage(id,c) values($1,$2)")
            .bind(token)
            .bind(self.c)
            .execute(&mut *t)
            .await
            .ok()?;
        t.commit().await.ok()?;
        let input: Vec<String> = std::iter::once(self.query.to_string())
            .chain(rows.iter().map(|(_, s)| s.clone()))
            .collect();
        let vectors = cfg.embed(&input).await?;
        let q = &vectors[0];
        let mut t = p.begin().await.ok()?;
        query("delete from memory_vectors v using memories m where v.source=m.id and m.c=$1 and m.mock=$2 and m.serial=$3 and m.audience=$4 and v.provider=$5 and cardinality(embedding)<>$6")
 .bind(self.c).bind(self.mock).bind(self.serial).bind(self.audience).bind(&self.key).bind(q.len() as i32).execute(&mut *t).await.ok()?;
        for ((id, _), v) in rows.iter().zip(&vectors[1..]) {
            query("insert into memory_vectors values($1,$2,$3) on conflict do nothing")
                .bind(id)
                .bind(&self.key)
                .bind(v)
                .execute(&mut *t)
                .await
                .ok()?;
        }
        let ids=query_scalar("with allowed as materialized (select id,embedding from memories m join memory_vectors v on v.source=m.id where c=$1 and mock=$2 and serial=$3 and audience=$4 and provider=$5 and cardinality(embedding)=cardinality($6::real[]))
 select id from allowed where (embedding::vector <=> $6::real[]::vector)<0.75 order by embedding::vector <=> $6::real[]::vector,id desc limit 12")
 .bind(self.c).bind(self.mock).bind(self.serial).bind(self.audience).bind(&self.key).bind(q).fetch_all(&mut *t).await.ok()?;
        t.commit().await.ok()?;
        Some(ids)
    }
}
pub(super) async fn recall(
    p: &PgPool,
    game: &Game,
    cfg: &Config,
    embed: bool,
    token: Id,
) -> (Value, &'static str) {
    let g = &game.g;
    let scope = Scope {
        c: game.c,
        mock: game.mock,
        serial: g["serial"].as_i64().unwrap(),
        audience: g["target"].as_i64().unwrap_or(-1) as i32,
        query: g["action"].as_str().unwrap_or(""),
        key: cfg.vector_key(),
    };
    let ids = if embed && eligible(cfg, g) {
        scope.semantic(p, cfg, token).await
    } else {
        None
    };
    ranked(p, scope, ids, None).await
}

pub(super) async fn local(p: &PgPool, game: &Game, id: usize, query: &str) -> Value {
    let scope = Scope {
        c: game.c,
        mock: game.mock,
        serial: game.g["serial"].as_i64().unwrap(),
        audience: id as i32,
        query,
        key: vec![],
    };
    ranked(p, scope, None, turn::place(&game.g).as_str())
        .await
        .0
}

async fn ranked(
    p: &PgPool,
    scope: Scope<'_>,
    ids: Option<Vec<i64>>,
    place: Option<&str>,
) -> (Value, &'static str) {
    let mode = if ids.is_some() { "hybrid" } else { "text" };
    let rows:Result<Vec<Value>,_>=query_scalar("with allowed as materialized (
 select id,turn,author,reason,place,body,document from memories where c=$1 and mock=$2 and serial=$3 and audience=$4 and ($7::text is null or place=$7)),
 terms as (select coalesce(string_agg(quote_literal(word),' | ')::tsquery,plainto_tsquery('portuguese',$5)) as terms from unnest(tsvector_to_array(to_tsvector('portuguese',$5))) as tokens(word)),
 ranked as (select *,case when document @@ terms then ts_rank(document,terms) else 0 end + case when position(lower($5) in lower(body))>0 and $5<>'' then 1 else 0 end as score,
 array_position($6::bigint[],id) sem,row_number() over(order by turn desc,id desc) recent from allowed cross join terms),
 combined as (select *,row_number() over(order by score desc,id desc) lex from ranked)
 select jsonb_build_object('turn',turn,'author',author,'reason',reason,'place',place,'text',case when length(body)<=450 then body
 when position(lower($5) in lower(body))>0 and $5<>'' then substring(body from greatest(1,position(lower($5) in lower(body))-200) for 450)
 when document @@ terms then left(ts_headline('portuguese',body,terms,'MaxFragments=1,MinWords=8,MaxWords=35'),450)
 else left(body,450) end) from combined
 where recent<=2 or sem is not null or score>0
 order by (case when recent<=2 then 1 else 0 end + case when score>0 then 1.0/(10+lex) else 0 end + coalesce(1.0/(10+sem),0)) * case when reason='Autoria' then 1.1 else 1 end desc,turn desc,id desc limit 18")
 .bind(scope.c).bind(scope.mock).bind(scope.serial).bind(scope.audience).bind(scope.query).bind(ids.unwrap_or_default()).bind(place).fetch_all(p).await;
    let Ok(rows) = rows else {
        return (json!([]), "unavailable");
    };
    let mut budget = 3000;
    let mut snippets = vec![];
    let mut seen = std::collections::HashSet::new();
    for r in rows {
        if seen.insert((r["author"].clone(), r["text"].clone())) {
            let size = r.to_string().chars().count() + 1;
            if size <= budget {
                budget -= size;
                snippets.push(r)
            }
        }
        if snippets.len() == 6 {
            break;
        }
    }
    (json!(snippets), mode)
}
