use super::*;
pub async fn step(p: &PgPool) -> Result<bool, sqlx::Error> {
    let job:Option<(Id,Id,i64)>=query_as("update requests set token=token+1,lease=now()+interval '5 seconds' where (c,id)=(select c,id from requests where status='pending' and lease<now() order by lease for update skip locked limit 1) returning c,id,token").fetch_optional(p).await?;
    let Some((c, id, token)) = job else {
        return Ok(false);
    };
    finish(p, c, id, token).await?;
    Ok(true)
}
async fn finish(p: &PgPool, c: Id, id: Id, token: i64) -> Result<(), sqlx::Error> {
    let mut t = p.begin().await?;
    let v: i64 = query_scalar("select version from campaigns where id=$1 for update")
        .bind(c)
        .fetch_one(&mut *t)
        .await?;
    let Some((item,expected))=query_as::<_,(Id,i64)>("select item,expected from requests where c=$1 and id=$2 and token=$3 and lease>clock_timestamp() and status='pending' for update").bind(c).bind(id).bind(token).fetch_optional(&mut *t).await? else{return Ok(())};
    let (actor,room,at,holder):(Id,Id,Option<Id>,Option<Id>)=query_as("select a.id,a.room,k.room,k.actor from actors a join custody k using(c) where c=$1 and k.item=$2").bind(c).bind(item).fetch_one(&mut *t).await?;
    let status = if expected != v {
        "conflict"
    } else if !taverna::can_take(at == Some(room), holder.is_some()) {
        "rejected"
    } else {
        query("update custody set room=null,actor=$3 where c=$1 and item=$2")
            .bind(c)
            .bind(item)
            .bind(actor)
            .execute(&mut *t)
            .await?;
        query("insert into events(c,seq,request_id,kind,payload) values($1,$2,$3,'taken',$4)")
            .bind(c)
            .bind(v + 1)
            .bind(id)
            .bind(json!({"actor":actor,"room":room,"item":item}))
            .execute(&mut *t)
            .await?;
        query("update campaigns set version=version+1 where id=$1")
            .bind(c)
            .execute(&mut *t)
            .await?;
        "done"
    };
    let updated =
        query("update requests set status=$3 where c=$1 and id=$2 and lease>clock_timestamp()")
            .bind(c)
            .bind(id)
            .bind(status)
            .execute(&mut *t)
            .await?;
    if updated.rows_affected() == 1 {
        t.commit().await?
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "requires a disposable TEST_DATABASE_URL"]
    async fn expired_worker_cannot_commit() {
        let p = PgPool::connect(&std::env::var("TEST_DATABASE_URL").unwrap())
            .await
            .unwrap();
        sqlx::raw_sql(include_str!("../schema.sql"))
            .execute(&p)
            .await
            .unwrap();
        let mut headers = HeaderMap::new();
        headers.insert("x-session", Id::new_v4().to_string().parse().unwrap());
        let (_, Json(room)) =
            campaigns::create(State(p.clone()), headers.clone(), axum::body::Bytes::new())
                .await
                .unwrap();
        let c = serde_json::from_value(room["id"].clone()).unwrap();
        let id = Id::new_v4();
        let a = Take {
            request_id: id,
            expected_version: 1,
            item_id: serde_json::from_value(room["item"].clone()).unwrap(),
        };
        let _ = submit(State(p.clone()), headers.clone(), Path(c), Json(a))
            .await
            .unwrap();
        query("update requests set token=1,lease=now()-interval '1 second' where c=$1")
            .bind(c)
            .execute(&p)
            .await
            .unwrap();
        finish(&p, c, id, 1).await.unwrap();
        assert_eq!(
            show(State(p.clone()), headers.clone(), Path(c))
                .await
                .unwrap()
                .0,
            room
        );
        query("update requests set token=2,lease=now()+interval '5 seconds' where c=$1")
            .bind(c)
            .execute(&p)
            .await
            .unwrap();
        finish(&p, c, id, 1).await.unwrap();
        assert_eq!(
            show(State(p.clone()), headers.clone(), Path(c))
                .await
                .unwrap()
                .0,
            room
        );
        finish(&p, c, id, 2).await.unwrap();
        assert_eq!(
            show(State(p), headers, Path(c)).await.unwrap().0["version"],
            2
        );
    }
}
