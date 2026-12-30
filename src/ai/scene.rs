use super::*;
pub(super) type Tx<'a> = sqlx::Transaction<'a, sqlx::Postgres>;
const BAD: S = S::CONFLICT;
pub(super) fn private(_: sqlx::Error) -> S {
    S::INTERNAL_SERVER_ERROR
}
const USED: &str =
    "select count(*) from scene_usage where started>=date_trunc('day',clock_timestamp(),'UTC')";
pub fn routes() -> Router<PgPool> {
    Router::new()
        .route("/api/campaigns/{c}/scene/memory", post(memory::inspect))
        .route("/api/campaigns/{c}/scene", get(read).post(send))
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Cmd {
    id: Id,
    revision: Id,
    version: i64,
    seq: i64,
    kind: String,
    text: String,
    confirmed: bool,
    #[serde(default)]
    target: Option<usize>,
    #[serde(default)]
    embed: bool,
    #[serde(
        default,
        rename = "groupLimit",
        skip_serializing_if = "Option::is_none"
    )]
    group_limit: Option<u8>,
}

fn effective(cap: u8, approved: Option<u8>) -> u8 {
    cap.min(approved.unwrap_or(1))
}
pub(super) struct Game {
    pub(super) c: Id,
    pub(super) mock: bool,
    pub(super) seq: i64,
    pub(super) g: Value,
    pub(super) sheet: Value,
    pub(super) config: Value,
}
impl Game {
    pub(super) async fn load(t: &mut Tx<'_>, c: Id, cfg: &Config) -> Result<Self, S> {
        let mock = cfg.mode == "mock";
        let (book,serial,sheet,mut config):(Value,i64,Value,Value)=query_as("select d.parts,d.serial,s.body,m.config from campaigns m join sheets s on s.c=m.id join dossiers d on d.c=m.id where m.id=$1 and d.mock=$2 and d.state=$3 and not ($2 and exists(select 1 from dossiers where c=$1 and state='ready'))").bind(c).bind(mock).bind(if mock{"preview"}else{"ready"}).fetch_optional(&mut **t).await.map_err(private)?.ok_or(BAD)?;
        let row:Option<(i64,Value,bool,bool)>=query_as("select seq,game,coalesce(expires<=clock_timestamp(),false),revision is distinct from $3 from scenes where c=$1 and mock=$2 for update").bind(c).bind(mock).bind(cfg.revision).fetch_optional(&mut **t).await.map_err(private)?;
        let (seq,mut g,expired,replaced)=row.unwrap_or_else(||(0,json!({"book":book,"serial":serial,"phase":"idle","child":config["audience"]=="infantil","at":0,"found":[],"turns":[]}),false,false));
        // Keep the checkpoint out of all projections, including retrieval and indexing.
        let pending = g.as_object_mut().unwrap().remove("pendingScene");
        let recover = expired && !replaced && g["phase"] == "running" && pending.is_some();
        if recover {
            g = pending.unwrap();
            latest(&mut g)["stopReason"] = json!("interrupted");
        } else if (expired || replaced) && g["phase"] == "running" {
            g["phase"] = json!("paused");
            g["failure"] = json!("interrupted");
            query("update scenes set game=$3,token=null where c=$1 and mock=$2")
                .bind(c)
                .bind(mock)
                .bind(&g)
                .execute(&mut **t)
                .await
                .map_err(private)?;
        }
        // Resolve legacy preferences only in the in-memory scene.
        if config["narrativeStyle"].is_null() {
            config["narrativeStyle"] = json!(crate::campaigns::NarrativeStyle::default());
        }
        memory::sync_party(&mut g, &config);
        progress::init(&mut g, &sheet["gold"]);
        if !mock && !g["journal"].is_null() {
            g["journal"]["gold"] = sheet["gold"].clone()
        }
        let mut game = Self {
            c,
            mock,
            seq,
            g,
            sheet,
            config,
        };
        if recover {
            game.save(t, cfg, None, true).await?;
        } else {
            game.index(t).await?;
        }
        Ok(game)
    }
    async fn save(
        &mut self,
        t: &mut Tx<'_>,
        cfg: &Config,
        token: Option<Id>,
        publish: bool,
    ) -> Result<(), S> {
        self.seq += 1;
        if publish {
            progress::init(&mut self.g, &self.sheet["gold"]);
            progress::sync(&mut self.g);
        }
        if publish && !self.mock {
            if self.g["journal"]["gold"] != self.sheet["gold"] {
                self.sheet["gold"] = self.g["journal"]["gold"].clone();
                query("update sheets set body=$2 where c=$1")
                    .bind(self.c)
                    .bind(&self.sheet)
                    .execute(&mut **t)
                    .await
                    .map_err(private)?;
            }
            let turn = self.g["turns"].as_array().unwrap().last().unwrap();
            let v: i64 = query_scalar(
                "update campaigns set version=version+1 where id=$1 returning version",
            )
            .bind(self.c)
            .fetch_one(&mut **t)
            .await
            .map_err(private)?;
            query("insert into events(c,seq,kind,payload) values($1,$2,'scene',$3)")
                .bind(self.c)
                .bind(v)
                .bind(json!({"scene":turn,"journal":self.g["journal"]}))
                .execute(&mut **t)
                .await
                .map_err(private)?;
        }
        query("insert into scenes(c,mock,seq,game,token,expires,revision) values($1,$2,$3,$4,$5,clock_timestamp()+make_interval(secs=>$6),$7) on conflict(c,mock) do update set seq=$3,game=$4,token=$5,expires=excluded.expires,revision=$7")
 .bind(self.c).bind(self.mock).bind(self.seq).bind(&self.g).bind(token).bind(cfg.timeout as f64+10.).bind(cfg.revision).execute(&mut **t).await.map_err(private)?;
        if publish {
            self.index(t).await?
        }
        Ok(())
    }
    fn group_available(&self, cfg: &Config) -> bool {
        !self.mock
            && cfg.error.is_none()
            && cfg.group_cap > 1
            && self.config["audience"] == "adulto"
            && self.g["child"] == false
            && if self.g["phase"] == "idle" {
                memory::candidate(&self.g).is_some()
            } else {
                memory::present(&self.g).is_some()
            }
    }

    async fn public(&self, t: &mut Tx<'_>, cfg: &Config) -> Reply {
        let g = &self.g;
        // A read can finish an expired scene and advance the campaign version.
        let v: i64 = query_scalar("select version from campaigns where id=$1")
            .bind(self.c)
            .fetch_one(&mut **t)
            .await
            .map_err(private)?;
        let used: i64 = query_scalar(USED)
            .fetch_one(&mut **t)
            .await
            .map_err(private)?;
        let usage:Value=query_scalar("select jsonb_build_object('tokens',coalesce(sum(coalesce(input,0)::numeric+coalesce(output,0)),0),'partial',count(*) filter(where input is null or output is null)>0) from scene_usage where c=$1").bind(self.c).fetch_one(&mut **t).await.map_err(private)?;
        let started = !g["turns"].as_array().unwrap().is_empty();
        let revealed = !g["roll"].is_null() && g["phase"] != "hidden";
        let mut turns = g["turns"].clone();
        for t in turns.as_array_mut().unwrap() {
            t["recoverable"] = json!(continuity::recoverable(g, t));
        }
        let vectors = retrieval::status(t, cfg, g).await?;
        Ok(Json(
            json!({"groupCap":cfg.group_cap,"groupAvailable":self.group_available(cfg) && cfg.scene_budget-used >= 2,"canDescribe":self.can_describe(),"journal":g["journal"],"vectors":vectors,"npcModel":cfg.models[1],"world":started.then(||world::public(g)),"people":memory::present_all(g),"present":memory::present(g),"legacy":memory::legacy(g),"candidate":memory::legacy(g).then(||memory::known(g)),"version":v,"seq":self.seq,"revision":cfg.revision,"model":cfg.models[0],"mode":cfg.mode,"cap":cfg.scene_cap,"remaining":(cfg.scene_budget-used).max(0),"usage":usage,"phase":g["phase"],"failure":g["failure"],"turns":turns,"place":started.then(||turn::place(g)),"plan":g["plan"],"reason":g["reason"],"action":g["action"],"clue":revealed.then(||&g["clue"]),"note":revealed.then(||&g["effect"]["note"]),"roll":revealed.then(||&g["roll"]),"investigate":g["proposal"]["kind"]=="search","serial":g["serial"]}),
        ))
    }
    fn can_describe(&self) -> bool {
        let g = &self.g;
        !self.mock
            && g["child"] == false
            && g["phase"] == "ready"
            && !progress::locked(g)
            && !memory::legacy(g)
            && g["turns"]
                .as_array()
                .and_then(|ts| ts.last())
                .is_some_and(|t| {
                    t["kind"] == "move"
                        && t["localTravel"] == true
                        && t["roll"].is_null()
                        && t["from"].is_string()
                        && t["from"] != t["place"]
                        && t["place"] == turn::place(g)
                })
    }
    fn transition(&mut self, a: &Cmd) -> Result<bool, S> {
        let describe = a.kind == "describe" && a.target.is_none() && self.can_describe();
        let g = &mut self.g;
        if memory::legacy(g) {
            if a.kind != "presence" {
                return Err(BAD);
            }
            if let Some(i) = a.target
                && memory::known(g).is_none_or(|v| v["id"] != i)
            {
                return Err(BAD);
            }
            g["present"] = json!(a.target);
            progress::sync(g);
            return Ok(false);
        }
        if let Some(run) = progress::command(g, &a.kind, a.target, &a.text)? {
            return Ok(run);
        }
        match (g["phase"].as_str().unwrap(), a.kind.as_str()) {
            ("idle", "open") => g["action"] = json!(""),
            ("ready", "describe") if describe => {
                g["describe"] = json!(true);
                g["action"] = json!("Descrever o local");
            }
            ("ready", "introduce") => {
                continuity::recover(g, a.target.ok_or(BAD)?, &a.text)?;
                return Ok(false);
            }
            ("ready", "talk") if !a.text.trim().is_empty() && a.text.chars().count() <= 2000 => {
                let target = a.target.ok_or(BAD)?;
                if !memory::present_all(g).iter().any(|v| v["id"] == target) {
                    return Err(BAD);
                }
                g["action"] = json!(a.text.trim());
                g["target"] = json!(target)
            }
            ("ready", "act") if !a.text.trim().is_empty() && a.text.chars().count() <= 2000 => {
                g["action"] = json!(a.text.trim())
            }
            ("paused", "settle") if !g["roll"].is_null() => {
                turn::settle(g);
                return Ok(false);
            }
            ("paused" | "test" | "confirm", "cancel") if g["roll"].is_null() => {
                turn::clear(g);
                if g["turns"].as_array().unwrap().is_empty() {
                    g["phase"] = json!("idle")
                }
                return Ok(false);
            }
            ("confirm", "confirm") => {
                turn::apply(g);
                turn::finish(g);
                return Ok(false);
            }
            ("test", "roll") => {
                turn::roll(g, &self.sheet)?;
                return Ok(false);
            }
            ("hidden", "reveal") => turn::apply(g),
            ("paused", "resume") => (),
            _ => return Err(BAD),
        }
        g["phase"] = json!("running");
        g["failure"] = Value::Null;
        Ok(true)
    }
}
async fn read(
    State(p): State<PgPool>,
    Path(c): Path<Id>,
    h: HeaderMap,
    Extension(cfg): Extension<Provider>,
) -> Reply {
    let (mut t, _) = commands::locked(&p, c, owner(&h)?).await?;
    let game = Game::load(&mut t, c, &cfg).await?;
    let out = game.public(&mut t, &cfg).await?;
    t.commit().await.map_err(private)?;
    Ok(out)
}
async fn send(
    State(p): State<PgPool>,
    Path(c): Path<Id>,
    h: HeaderMap,
    Extension(cfg): Extension<Provider>,
    Json(a): Json<Cmd>,
) -> Reply {
    let who = owner(&h)?;
    let (mut t, v) = commands::locked(&p, c, who).await?;
    let mut game = Game::load(&mut t, c, &cfg).await?;
    let old: Option<Value> = query_scalar("select body from scene_requests where c=$1 and id=$2")
        .bind(c)
        .bind(a.id)
        .fetch_optional(&mut *t)
        .await
        .map_err(private)?;
    if let Some(body) = old {
        if body != json!(a) {
            return Err(BAD);
        }
        let out = game.public(&mut t, &cfg).await?;
        t.commit().await.map_err(private)?;
        return Ok(out);
    }
    if a.group_limit.is_some_and(|n| !(1..=4).contains(&n))
        || !a.confirmed
        || a.version != v
        || a.seq != game.seq
        || a.revision != cfg.revision
        || cfg.error.is_some()
        || !matches!(
            a.kind.as_str(),
            "act" | "talk" | "introduce" | "advance" | "solve" | "recover" | "intervene"
        ) && !a.text.is_empty()
    {
        return Err(BAD);
    }
    if query_scalar::<_,bool>("select exists(select 1 from rolls where c=$1 and revealed_at is null) or exists(select 1 from dossiers where c=$1 and state='running' and expires>clock_timestamp())").bind(c).fetch_one(&mut *t).await.map_err(private)?{return Err(BAD)}
    let before = game.g["turns"].as_array().unwrap().len();
    let authorized = if matches!(a.kind.as_str(), "open" | "act")
        && a.target.is_none()
        && game.group_available(&cfg)
    {
        effective(cfg.group_cap, a.group_limit)
    } else {
        1
    };
    let mut limit = authorized;
    let mut run = game.transition(&a)?;
    let token = Id::new_v4();
    if run && !game.mock {
        let used = query_scalar::<_, i64>(USED)
            .fetch_one(&mut *t)
            .await
            .map_err(private)?;
        if used >= cfg.scene_budget {
            game.g["phase"] = json!("paused");
            game.g["failure"] = json!("quota");
            run = false;
        } else {
            limit = (cfg.scene_budget - used).min(i64::from(limit)) as u8;
        }
    }
    query("insert into scene_requests values($1,$2,$3)")
        .bind(c)
        .bind(a.id)
        .bind(json!(a))
        .execute(&mut *t)
        .await
        .map_err(private)?;
    let publish = game.g["turns"].as_array().unwrap().len() > before;
    game.save(&mut t, &cfg, run.then_some(token), publish)
        .await?;
    let out = game.public(&mut t, &cfg).await?;
    t.commit().await.map_err(private)?;
    if run {
        tokio::spawn(async move {
            let budget = Budget {
                limit,
                quota_limited: limit < authorized,
            };
            let _ = resolve(p, who, game, token, cfg, a.embed, budget).await;
        });
    }
    Ok(out)
}
fn parse_scene(text: &str) -> Option<Value> {
    // Some providers append a stray closing tag to an otherwise complete object.
    let text = text.trim_end();
    serde_json::from_str(text.strip_suffix("</pre>").unwrap_or(text)).ok()
}

#[test]
fn scene_json_rejects_extra_content() {
    assert_eq!(
        parse_scene(r#"{"kind":"look"}</pre> "#),
        Some(json!({"kind":"look"}))
    );
    assert!(parse_scene(r#"{} {} </pre>"#).is_none());
    assert!(parse_scene(r#"{} extra"#).is_none());
}

pub(super) async fn generate(
    cfg: &Config,
    prompt: &str,
    talk: bool,
    cap: u64,
    usage: &mut (Option<i64>, Option<i64>),
) -> Result<Value, &'static str> {
    let a = cfg.narrate(prompt, talk, cap).await?;
    *usage = (a.input, a.output);
    if a.truncated {
        return Err("truncated");
    }
    a.text.and_then(|x| parse_scene(&x)).ok_or("malformed")
}

struct Budget {
    limit: u8,
    quota_limited: bool,
}

async fn resolve(
    p: PgPool,
    who: Id,
    mut game: Game,
    token: Id,
    cfg: Provider,
    embed: bool,
    budget: Budget,
) -> Result<(), S> {
    let limit = budget.limit;
    let worker = Worker {
        p: &p,
        who,
        token,
        cfg: &cfg,
    };
    let pace = pace::select(&game.g, &game.config, cfg.scene_cap);
    let response = if game.mock {
        Ok(turn::mock(&game.g))
    } else {
        let (recall, mode) = retrieval::recall(&p, &game, &cfg, embed, token).await;
        game.g["retrieval"] = json!(mode);
        let talk = game.g["target"].is_number();
        let prompt = if talk {
            format!(
                "{} {}",
                pace.instruction(),
                memory::dialogue(&game.g, &recall)
            )
        } else {
            let mut prompt = turn::prompt_with(&game.g, &game.config, &game.sheet, &recall, &pace);
            group::instruct(&mut prompt, &game.g, limit);
            prompt
        };
        let Some(id) = worker.reserve(&game, 1).await? else {
            game.g["phase"] = json!("paused");
            game.g["failure"] = json!("quota");
            return worker.finish(&mut game).await;
        };
        let mut usage = (None, None);
        let raw = generate(&cfg, &prompt, talk, pace.tokens, &mut usage).await;
        worker.account(id, usage).await?;
        raw
    };
    // The persisted game stays running. Only the worker validates into this private copy.
    let mut accepted = game.g.clone();
    let plan = match response
        .and_then(|r| group::accept_initial(&mut accepted, r, &game.sheet, &pace, limit))
    {
        Ok(plan) => {
            game.g = accepted;
            plan
        }
        Err(reason) => {
            game.g["phase"] = json!("paused");
            if reason == "repeated" {
                game.g["repeated"] = json!(true);
            }
            game.g["failure"] = json!(reason);
            return worker.finish(&mut game).await;
        }
    };
    if !game.mock && game.g["phase"] == "ready" {
        let mut result = group::GroupResult {
            audience: vec![],
            public_action: None,
            messages: vec![],
            generation_count: 1,
            stop_reason: None,
        };
        if let Some(mut plan) = plan {
            result.audience = plan.audience.clone();
            result.public_action = plan.context.public_action.clone();
            while plan.context.messages.len() < plan.speakers.len() {
                group::attach(latest(&mut game.g), &result);
                worker.checkpoint(&game).await?;
                let Some((prompt, talk)) = plan.prompt(&p, &game).await else {
                    result.stop_reason = Some("invalid".into());
                    break;
                };
                let Some(id) = worker.reserve(&game, result.generation_count + 1).await? else {
                    result.stop_reason = Some("quota".into());
                    break;
                };
                result.generation_count += 1;
                let mut usage = (None, None);
                // PR 20's 10–60 word budget for a short reply.
                let raw = generate(&cfg, &prompt, talk, 256 + 4 * 60, &mut usage).await;
                worker.account(id, usage).await?;
                if let Err(reason) = raw.and_then(|r| plan.push(&game.g, r)) {
                    result.stop_reason = Some(reason.into());
                    break;
                }
                result.messages = plan.context.messages.clone();
            }
            if budget.quota_limited && plan.clipped && result.stop_reason.is_none() {
                result.stop_reason = Some("quota".into());
            }
        }
        group::attach(latest(&mut game.g), &result);
    }
    worker.finish(&mut game).await
}

fn latest(g: &mut Value) -> &mut Value {
    g["turns"].as_array_mut().unwrap().last_mut().unwrap()
}
struct Worker<'a> {
    p: &'a PgPool,
    who: Id,
    token: Id,
    cfg: &'a Config,
}
impl Worker<'_> {
    async fn active(&self, game: &Game, daily: bool) -> Result<Tx<'_>, S> {
        let (mut t, _) = commands::locked(self.p, game.c, self.who).await?;
        if daily {
            query("select pg_advisory_xact_lock(67851292)")
                .execute(&mut *t)
                .await
                .map_err(private)?;
        }
        query("select 1 from scenes where c=$1 and mock=$2 and token=$3 and seq=$4 and revision=$5 and expires>clock_timestamp() and game->>'phase'='running' for update")
            .bind(game.c).bind(game.mock).bind(self.token).bind(game.seq).bind(self.cfg.revision)
            .fetch_optional(&mut *t).await.map_err(private)?.ok_or(BAD)?;
        Ok(t)
    }
    async fn reserve(&self, game: &Game, count: u8) -> Result<Option<Id>, S> {
        let mut t = self.active(game, true).await?;
        if query_scalar::<_, i64>(USED)
            .fetch_one(&mut *t)
            .await
            .map_err(private)?
            >= self.cfg.scene_budget
        {
            return Ok(None);
        }
        let id = Id::new_v4();
        query("insert into scene_usage(token,c) values($1,$2)")
            .bind(id)
            .bind(game.c)
            .execute(&mut *t)
            .await
            .map_err(private)?;
        query("update scenes set expires=clock_timestamp()+make_interval(secs=>$2),game=case when $3::int>1 then jsonb_set(game,'{pendingScene,turns,-1,generationCount}',to_jsonb($3::int)) else game end where token=$1 and c=$4")
            .bind(self.token).bind(self.cfg.timeout as f64+10.).bind(i32::from(count))
            .bind(game.c).execute(&mut *t).await.map_err(private)?;
        t.commit().await.map_err(private)?;
        Ok(Some(id))
    }
    async fn account(&self, id: Id, usage: (Option<i64>, Option<i64>)) -> Result<(), S> {
        query("update scene_usage set input=$2,output=$3 where token=$1")
            .bind(id)
            .bind(usage.0)
            .bind(usage.1)
            .execute(self.p)
            .await
            .map_err(private)?;
        Ok(())
    }
    async fn checkpoint(&self, game: &Game) -> Result<(), S> {
        let mut t = self.active(game, false).await?;
        query("update scenes set game=jsonb_set(game,'{pendingScene}',$2) where c=$1 and token=$3")
            .bind(game.c)
            .bind(&game.g)
            .bind(self.token)
            .execute(&mut *t)
            .await
            .map_err(private)?;
        t.commit().await.map_err(private)
    }
    async fn finish(&self, game: &mut Game) -> Result<(), S> {
        let mut t = self.active(game, false).await?;
        let publish = game.g["phase"] == "ready";
        game.save(&mut t, self.cfg, None, publish).await?;
        t.commit().await.map_err(private)
    }
}

#[test]
fn describe_arrival() {
    let mut g =
        json!({"book":story::sample(false),"child":false,"at":0,"found":[],"turns":[],"action":""});
    turn::accept(
        &mut g,
        json!({"kind":"look","text":"A luz do farol pisca."}),
        &Value::Null,
    )
    .unwrap();
    progress::init(&mut g, &json!(10));
    g["action"] = json!("Procuro uma padaria");
    turn::accept(&mut g,json!({"kind":"look","text":"Ali.","expansion":{"place":"Padaria da Vila","people":[{"name":"Ana","profile":"Padeira da vila","motive":"Manter a loja aberta"}]}}),&Value::Null).unwrap();
    let mut game = Game {
        c: Id::new_v4(),
        mock: false,
        seq: 0,
        g,
        sheet: Value::Null,
        config: Value::Null,
    };
    let cmd = |kind: &str, target: Option<usize>| Cmd {
        id: Id::new_v4(),
        revision: Id::new_v4(),
        version: 0,
        seq: 0,
        kind: kind.into(),
        text: String::new(),
        confirmed: true,
        target,
        embed: false,
        group_limit: None,
    };
    let describe = cmd("describe", None);
    assert_eq!(game.transition(&describe), Err(BAD));
    game.g["phase"] = json!("test");
    game.g["proposal"] = json!({"kind":"move"});
    assert_eq!(game.transition(&cmd("cancel", None)), Ok(false));
    assert!(!game.can_describe());
    for outcome in ["Falha", "Sucesso"] {
        let before = game.g.clone();
        game.g["phase"] = json!("hidden");
        game.g["roll"] = json!({"outcome":outcome});
        game.g["proposal"] = json!({"kind":"move"});
        assert_eq!(game.transition(&cmd("reveal", None)), Ok(true));
        turn::accept(
            &mut game.g,
            json!({"kind":"look","text":"A poeira baixa."}),
            &game.sheet,
        )
        .unwrap();
        assert!(!game.can_describe());
        game.g = before;
    }
    let effects = |g: &Value| json!([g["at"], g["journal"], g["found"], g["clock"]]);
    for (to, words, text) in [
        (2, (150, 350), "O cheiro de pão vem do forno."),
        (0, (100, 200), "A maré cobriu os degraus da entrada."),
    ] {
        assert_eq!(game.transition(&cmd("travel", Some(to))), Ok(false));
        assert!(game.can_describe());
        let before = effects(&game.g);
        assert_eq!(game.transition(&describe), Ok(true));
        assert_eq!(game.transition(&describe), Err(BAD));
        assert_eq!(pace::select(&game.g, &game.config, 4096).words, words);
        for bad in [
            json!({"kind":"move"}),
            json!({"kind":"look","risk":true}),
            json!({"kind":"look","appearance":"Ana"}),
            json!({"kind":"look","expansion":{}}),
        ] {
            let mut reply = bad;
            reply["text"] = json!(text);
            assert!(turn::accept(&mut game.g, reply, &game.sheet).is_err());
        }
        game.g["phase"] = json!("paused");
        assert_eq!(game.transition(&cmd("resume", None)), Ok(true));
        turn::accept(&mut game.g, json!({"kind":"look","text":text}), &game.sheet).unwrap();
        progress::sync(&mut game.g);
        assert_eq!(effects(&game.g), before);
        assert_eq!(game.transition(&describe), Err(BAD));
    }

    let origin = turn::place(&game.g);
    let mut walk = cmd("act", None);
    walk.text = "Caminhar".into();
    assert_eq!(game.transition(&walk), Ok(true));
    turn::accept(
        &mut game.g,
        json!({"kind":"move","text":"Ao chegar, você vê uma fonte de pedra."}),
        &game.sheet,
    )
    .unwrap();
    let arrival = game.g["turns"].as_array().unwrap().last().unwrap();
    assert_eq!(arrival["kind"], "move");
    assert_eq!(arrival["from"], origin);
    assert_ne!(turn::place(&game.g), origin);
    assert!(arrival.get("localTravel").is_none());
    assert!(!game.can_describe());
    assert_eq!(game.transition(&describe), Err(BAD));
}

#[test]
fn group_consent() {
    assert_eq!(effective(4, None), 1);
    assert_eq!(effective(4, Some(2)), 2);
    assert_eq!(effective(1, Some(4)), 1);
    let old = json!({"id":Id::new_v4(),"revision":Id::new_v4(),"version":0,"seq":0,"kind":"open","text":"","confirmed":true,"target":null,"embed":false});
    assert_eq!(
        json!(serde_json::from_value::<Cmd>(old.clone()).unwrap()),
        old
    );
}
