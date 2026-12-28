use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

// A batch is one explicit authorization. Only the currently active batch may be resumed.
pub(super) struct Job {
    pub c: Id,
    pub owner: Id,
    pub batch: Id,
    pub lease: Id,
    pub timeout: u64,
}
impl Job {
    pub fn launch(self, p: PgPool, cfg: Provider) {
        tokio::spawn(async move {
            let Self {
                c,
                owner,
                batch,
                lease,
                timeout,
            } = self;
            let run = async {
                let (elapsed,wait):(f64,f64)=query_as("select extract(epoch from clock_timestamp()-batch_started)::float8, greatest(0,extract(epoch from retry_at-clock_timestamp()))::float8 from dossiers where c=$1 and lease=$2 and state='running'")
                    .bind(c).bind(lease).fetch_one(&p).await.map_err(private)?;
                let task = async {
                    tokio::time::sleep(Duration::from_secs_f64(wait)).await;
                    work(&p, c, owner, &cfg, lease, timeout).await
                };
                if cfg.total == 0 {
                    return task.await;
                }
                let remaining = cfg.total as f64 - elapsed;
                if remaining > 0.0
                    && let Ok(result) =
                        tokio::time::timeout(Duration::from_secs_f64(remaining), task).await
                {
                    return result;
                }
                query("update dossiers set state='paused',failure='total_timeout',retry_at=null where c=$1 and batch=$2 and revision=$3 and state='running'")
                    .bind(c).bind(batch).bind(cfg.revision).execute(&p).await.map_err(private)?;
                eprintln!("dossie evento=total_timeout");
                Ok(())
            };
            if let Err(code) = run.await {
                eprintln!("dossie evento=interrompido status={}", code.as_u16());
                let _=query("update dossiers set state='paused',failure='interrupted',retry_at=null where c=$1 and batch=$2 and revision=$3 and state='running'")
                    .bind(c).bind(batch).bind(cfg.revision).execute(&p).await;
            }
        });
    }
}

// Runs before the single app instance starts serving status requests.
pub(crate) async fn recover(p: &PgPool, cfg: Provider) -> Result<(), sqlx::Error> {
    if cfg.error.is_some() || !cfg.auto_continue || cfg.mode == "mock" {
        return Ok(());
    }
    let rows:Vec<(Id,Id,Id,Id)>=query_as("select d.c,m.owner,d.batch,d.lease from dossiers d join campaigns m on m.id=d.c join sheets s on s.c=d.c
        where not d.mock and d.state='running' and d.recoverable and d.version=m.version and d.revision<>$1 and d.destination=$2
        and d.input=jsonb_build_object('campaign',m.config,'hero',jsonb_build_object('name',s.body->'name','role',s.body->'role','skills',s.body->'skills'))")
        .bind(cfg.revision).bind(cfg.destination()).fetch_all(p).await?;
    for (c, owner, batch, old) in rows {
        let lease = Id::new_v4();
        let claim=query("update dossiers set lease=$3,revision=$4,last_activity=null,expires=greatest(clock_timestamp(),retry_at)+interval '30 seconds' where c=$1 and lease=$2 and state='running' and batch=$5")
            .bind(c).bind(old).bind(lease).bind(cfg.revision).bind(batch).execute(p).await?;
        if claim.rows_affected() == 1 {
            eprintln!("dossie evento=retomada");
            Job {
                c,
                owner,
                batch,
                lease,
                timeout: cfg.timeout,
            }
            .launch(p.clone(), cfg.clone());
        }
    }
    Ok(())
}

pub(super) async fn request(
    p: &PgPool,
    c: Id,
    token: Id,
    cfg: &Config,
    prompt: &str,
    timeout: u64,
) -> Result<provider::Answer, &'static str> {
    let activity = AtomicU64::new(0);
    let call = async {
        if cfg.streaming {
            cfg.stream(prompt, timeout, &activity).await
        } else if timeout > cfg.timeout {
            cfg.generate_long(prompt, timeout).await
        } else {
            cfg.generate(prompt).await
        }
    };
    tokio::pin!(call);
    let mut seen = 0;
    let mut heartbeat = tokio::time::interval(Duration::from_secs(2));
    heartbeat.tick().await;
    loop {
        tokio::select! {
            result=&mut call=>return result,
            _=heartbeat.tick()=>{
                let now=activity.load(Ordering::Relaxed);
                let update=query("update dossiers set expires=clock_timestamp()+interval '30 seconds',last_activity=case when $3 then clock_timestamp() else last_activity end where c=$1 and lease=$2 and state='running' and expires>clock_timestamp()")
                    .bind(c).bind(token).bind(now!=seen).execute(p).await.map_err(|_|"interrupted")?;
                if update.rows_affected()==0{return Err("interrupted")}
                seen=now;
            }
        }
    }
}
