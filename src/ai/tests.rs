use super::*;
use axum::response::IntoResponse;
use sqlx::postgres::PgConnectOptions;
use std::sync::atomic::{AtomicUsize, Ordering};

async fn serve(routes: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    base
}
#[tokio::test]
async fn provider_errors() {
    let hits = Arc::new(AtomicUsize::new(0));
    let observed = hits.clone();
    let count = hits.clone();
    let base = serve(
        Router::new()
            .route(
                "/models",
                get(move || async move {
                    if count.fetch_add(1, Ordering::SeqCst) == 0 {
                        return S::SERVICE_UNAVAILABLE.into_response();
                    }
                    Json(json!({"data":[{"id":"mestre"}]})).into_response()
                }),
            )
            .route(
                "/chat/completions",
                post(|| async { Json(json!({"choices":[{"message":{"content":"Olá"}}]})) }),
            )
            .route("/empty/chat/completions",post(||async{Json(json!({"choices":[{"message":{"content":null}}],"usage":{"prompt_tokens":12,"completion_tokens":64}}))}))
            .route("/bad/models", get(|| async { S::UNAUTHORIZED }))
            .route("/large/models", get(|| async { "x".repeat(300000) }))
            .route(
                "/retry/chat/completions",
                post(move || async move {
                    hits.fetch_add(1, Ordering::SeqCst);
                    S::SERVICE_UNAVAILABLE
                }),
            )
            .route(
                "/redirect/models",
                get(|| async { axum::response::Redirect::temporary("/models") }),
            )
            .route(
                "/secret/chat/completions",
                post(|| async {
                    Json(json!({"choices":[{"message":{"content":"sentinel_private4"}}]}))
                }),
            )
            .route(
                "/slow/chat/completions",
                post(|| async { tokio::time::sleep(Duration::from_secs(2)).await }),
            ),
    )
    .await;
    let cfg = provider::fixture(&base);
    assert_eq!(cfg.model(Role::Summary), "mestre");
    assert!(cfg.run(Operation::Connect, Role::Gm).await.is_ok());
    assert_eq!(
        cfg.run(Operation::Connect, Role::Npc).await.err(),
        Some("missing")
    );
    let answer = cfg.run(Operation::Generate, Role::Gm).await.unwrap();
    assert_eq!(answer.input, None);
    assert_eq!(answer.output, None);
    for (path, reason) in [
        ("bad", "auth"),
        ("absent", "unsupported"),
        ("large", "oversize"),
        ("redirect", "refused"),
    ] {
        assert_eq!(
            provider::fixture(&format!("{base}/{path}"))
                .run(Operation::Connect, Role::Gm)
                .await
                .err(),
            Some(reason)
        );
    }
    for (path, reason) in [("slow", "timeout"), ("retry", "unavailable")] {
        assert_eq!(
            provider::fixture(&format!("{base}/{path}"))
                .run(Operation::Generate, Role::Gm)
                .await
                .err(),
            Some(reason)
        );
    }
    let hidden = provider::fixture(&format!("{base}/secret"))
        .run(Operation::Generate, Role::Gm)
        .await
        .unwrap();
    assert!(hidden.text.is_none());
    assert_eq!(observed.load(Ordering::SeqCst), 4);
    let empty = provider::fixture(&format!("{base}/empty"))
        .run(Operation::Generate, Role::Gm)
        .await
        .unwrap();
    assert_eq!(
        (empty.text, empty.input, empty.output),
        (None, Some(12), Some(64))
    );
}

#[tokio::test]
#[ignore = "requires disposable TEST_DATABASE_URL"]
async fn global_limit() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let db = PgPool::connect(&url).await.unwrap();
    let schema = format!("test_{}", Id::new_v4().simple());
    query(&format!("create schema {schema}"))
        .execute(&db)
        .await
        .unwrap();
    let opt = url
        .parse::<PgConnectOptions>()
        .unwrap()
        .options([("search_path", &schema)]);
    let p = PgPool::connect_with(opt).await.unwrap();
    sqlx::raw_sql(include_str!("../../schema.sql"))
        .execute(&p)
        .await
        .unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let count = hits.clone();
    let base=serve(Router::new().route("/chat/completions",post(move|h:HeaderMap,Json(body):Json<Value>|async move{
 assert_eq!(h["authorization"],"Bearer sentinel_private4");
 assert_eq!(body,json!({"model":"ator","messages":[{"role":"user","content":"Descreva uma taverna em uma única frase curta em português."}],"max_tokens":64,"stream":false}));
 count.fetch_add(1,Ordering::SeqCst);
 Json(json!({"choices":[{"message":{"content":"Olá"}}],"usage":{"prompt_tokens":10,"completion_tokens":2}}))
 }))).await;
    let cfg = Arc::new(provider::fixture(&base));
    let mut a = HeaderMap::new();
    a.insert("x-session", Id::new_v4().to_string().parse().unwrap());
    let mut b = HeaderMap::new();
    b.insert("x-session", Id::new_v4().to_string().parse().unwrap());
    let request = |id| Attempt {
        id,
        revision: cfg.revision,
        role: Role::Npc,
        operation: Operation::Generate,
        confirmed: Some(Role::Npc),
    };
    let call = |who, config, cmd| run(State(p.clone()), who, Extension(config), Json(cmd));
    let new_cfg = Arc::new(provider::fixture(&base));
    assert_eq!(
        call(a.clone(), new_cfg.clone(), request(Id::new_v4()))
            .await
            .unwrap_err(),
        S::CONFLICT
    );
    let mut unconfirmed = request(Id::new_v4());
    unconfirmed.confirmed = Some(Role::Gm);
    assert_eq!(
        call(a.clone(), cfg.clone(), unconfirmed).await.unwrap_err(),
        S::FORBIDDEN
    );
    let (i, j) = (Id::new_v4(), Id::new_v4());
    let (first, second) = tokio::join!(
        call(a.clone(), cfg.clone(), request(i)),
        call(b.clone(), cfg.clone(), request(j))
    );
    let (who, id, ok, denied) = if first.is_ok() {
        (a, i, first, second)
    } else {
        (b, j, second, first)
    };
    assert_eq!(denied.unwrap_err(), S::TOO_MANY_REQUESTS);
    let result = ok.unwrap().0;
    assert_eq!(result["text"], "Olá");
    assert_eq!(result["input_tokens"], 10);
    let repeated = call(who.clone(), new_cfg.clone(), request(id))
        .await
        .unwrap()
        .0;
    assert!(repeated.get("text").is_none());
    let mut fresh = request(Id::new_v4());
    fresh.revision = new_cfg.revision;
    assert_eq!(
        call(who.clone(), new_cfg.clone(), fresh).await.unwrap_err(),
        S::TOO_MANY_REQUESTS
    );
    let info = panel(State(p.clone()), who, Extension(new_cfg))
        .await
        .unwrap()
        .0;
    assert_eq!(info["remaining"], 0);
    assert_eq!(info["today"][0]["output"], 2);
    assert!(!info.to_string().contains("sentinel_private4"));
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    let stored: String = query_scalar("select to_jsonb(a)::text from ai_attempts a")
        .fetch_one(&p)
        .await
        .unwrap();
    for secret in ["sentinel_private4", "Olá", "Descreva uma taverna", &base] {
        assert!(!stored.contains(secret))
    }
    query("update ai_attempts set status='running', expires=now()-interval '1 second'")
        .execute(&p)
        .await
        .unwrap();
    expire(&p).await.unwrap();
    let status: String = query_scalar("select status from ai_attempts")
        .fetch_one(&p)
        .await
        .unwrap();
    assert_eq!(status, "interrupted");
    p.close().await;
    query(&format!("drop schema {schema} cascade"))
        .execute(&db)
        .await
        .unwrap();
}
#[tokio::test]
#[ignore = "requires disposable TEST_DATABASE_URL"]
async fn adventure_recovery() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let db = PgPool::connect(&url).await.unwrap();
    let schema = format!("test_{}", Id::new_v4().simple());
    query(&format!("create schema {schema}"))
        .execute(&db)
        .await
        .unwrap();
    let opt = url
        .parse::<PgConnectOptions>()
        .unwrap()
        .options([("search_path", &schema)]);
    let p = PgPool::connect_with(opt).await.unwrap();
    sqlx::raw_sql(include_str!("../../schema.sql"))
        .execute(&p)
        .await
        .unwrap();
    let who = Id::new_v4();
    let c = Id::new_v4();
    let actor = Id::new_v4();
    query("insert into campaigns(id,owner,config) values($1,$2,$3)")
        .bind(c)
        .bind(who)
        .bind(json!({"participants":[],"audience":"adulto"}))
        .execute(&p)
        .await
        .unwrap();
    query("insert into actors(c,id) values($1,$2)")
        .bind(c)
        .bind(actor)
        .execute(&p)
        .await
        .unwrap();
    query("insert into sheets values($1,$2,$3)")
        .bind(c)
        .bind(actor)
        .bind(json!({"name":"Lua","skills":[],"role":"Guia","gold":99,"notes":"privado"}))
        .execute(&p)
        .await
        .unwrap();
    query("insert into events(c,seq,kind,payload) select id,1,'configured',jsonb_build_object('config',config,'item',null) from campaigns").execute(&p).await.unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let count = hits.clone();
    let base=serve(Router::new().route("/chat/completions",post(move|Json(body):Json<Value>|{
 let i=count.fetch_add(1,Ordering::SeqCst);
 async move{
 assert_eq!(body["model"],"mestre");assert_eq!(body["max_tokens"],2048);
 assert!(!body.to_string().contains("privado"));
 let content=match i{
 0..=2=>story::sample(false)[i].to_string(),
 3=>"invalid".into(),
 4=>{tokio::time::sleep(Duration::from_millis(200)).await;story::sample(false)[3].to_string()},
 5..=6=>story::sample(false)[i-2].to_string(),
 _=>panic!("unexpected call")
 };
 Json(json!({"choices":[{"message":{"content":content}}],"usage":{"prompt_tokens":2,"completion_tokens":3}}))
 }
 }))).await;
    let client = reqwest::Client::new();
    let mut batch = Value::Null;
    for (n, expected) in ["malformed", "quota", "interrupted", "ready"]
        .into_iter()
        .enumerate()
    {
        let mut cfg = provider::fixture(&base);
        if n == 1 {
            cfg.budget = 4
        } else if n >= 2 {
            cfg.budget = -1;
        }
        let revision = cfg.revision;
        let api = serve(
            dossier::routes()
                .layer(Extension(Arc::new(cfg)))
                .with_state(p.clone()),
        )
        .await;
        let path = format!("{api}/api/campaigns/{c}/dossier");
        if n == 2 {
            let view: Value = client
                .get(&path)
                .header("x-session", who.to_string())
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            assert!(view["remaining"].is_null());
            assert_eq!(view["failure"], "quota_restored");
            assert_eq!(view["action"], "resume");
        }
        let id = Id::new_v4();
        let body = json!({"id":id,"revision":revision,"version":1,"action":if n==0{"start"}else{"resume"},"confirmed":true,"batch":batch});
        let r = client
            .post(&path)
            .header("x-session", who.to_string())
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::OK);
        batch = json!(id);
        if n == 2 {
            for _ in 0..100 {
                if hits.load(Ordering::SeqCst) == 5 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await
            }
            query("update dossiers set expires=now()-interval '1 second'")
                .execute(&p)
                .await
                .unwrap();
        }
        let mut state = Value::Null;
        for _ in 0..100 {
            state = client
                .get(&path)
                .header("x-session", who.to_string())
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            if state["state"] != "running" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(!state.to_string().contains("Farol"));
        if n < 3 {
            assert_eq!(state["failure"], expected, "{state}");
            assert_eq!(state["done"], 3);
        } else {
            assert_eq!(state["state"], expected);
        }
    }
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(hits.load(Ordering::SeqCst), 7);
    let mut h = HeaderMap::new();
    h.insert("x-session", who.to_string().parse().unwrap());
    let state = replay(State(p.clone()), h, Path(c)).await.unwrap().0;
    assert_eq!(state["history"], json!([{"sealed":true}]));
    assert_eq!(
        query_scalar::<_, i32>("select jsonb_array_length(parts) from dossiers")
            .fetch_one(&p)
            .await
            .unwrap(),
        5
    );
    p.close().await;
    query(&format!("drop schema {schema} cascade"))
        .execute(&db)
        .await
        .unwrap();
}
#[tokio::test]
#[ignore = "requires disposable TEST_DATABASE_URL"]
async fn scene_recovery() {
    let (db, p, schema) = scene_db().await;
    let mut book = story::sample(false);
    // The first goal is public from PR 9. Future goals and all criteria stay private.
    book[1][1]["goal"] = json!("sentinelaSecreta");
    book[1][0]["when"] = json!("sentinelaSecretaCritério");
    let (who, c) = scene_campaign(&p, book).await;
    let hits = Arc::new(AtomicUsize::new(0));
    let count = hits.clone();
    let base=serve(Router::new().route("/chat/completions",post(move|Json(body):Json<Value>|{
 let i=count.fetch_add(1,Ordering::SeqCst);
 async move{
 match i {0=>assert_eq!(body["max_tokens"],2048),1|2|6|7=>assert_eq!(body["max_tokens"],656),3=>assert_eq!(body["max_tokens"],1056),_=>assert!(matches!(body["max_tokens"].as_u64(),Some(1056|2048)))}
 assert!(!body.to_string().contains("sentinelaSecreta"));
 let content=match i{
 0=>json!({"kind":"look","text":"Uma luz no cais. O que você faz?"}).to_string(),
 1|2=>{
 assert_eq!(body.to_string().contains("Prossiga a partir do último fato"), i==2);
 json!({"kind":"look","text":"UMA LUZ NO CAIS! O que você faz?"}).to_string()
 },
 3=>json!({"kind":"move","text":"Uma luz no cais. O que você faz?","risk":true,"attr":1,"skill":0,"dc":10,"reason":"A ponte está solta."}).to_string(),
 4=>"malformed".into(),
 5=>json!({"kind":"look","text":"O vento sopra."}).to_string(),
 6=>json!({"kind":"move","text":"Você foi embora."}).to_string(),
 7=>json!({"kind":"look","text":"sentinelaSecreta"}).to_string(),
 _=>panic!("unexpected call")
 };
 Json(json!({"choices":[{"message":{"content":content}}],"usage":{"prompt_tokens":2,"completion_tokens":3}}))
 }
 }))).await;
    let mut cfg = provider::fixture(&base);
    cfg.scene_budget = 8;
    let api = serve(
        scene::routes()
            .layer(Extension(Arc::new(cfg)))
            .with_state(p.clone()),
    )
    .await;
    let path = format!("{api}/api/campaigns/{c}/scene");
    let client = reqwest::Client::new();
    let get = || async {
        client
            .get(&path)
            .header("x-session", who.to_string())
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap()
    };
    let mut state = get().await;
    let mut faces = Value::Null;
    let mut snapshot = None;
    for (kind, text, phase) in [
        ("open", "", "ready"),
        ("act", "Observar", "paused"),
        ("resume", "", "paused"),
        ("cancel", "", "ready"),
        ("act", "Atravessar correndo", "test"),
        ("roll", "", "hidden"),
        ("reveal", "", "paused"),
        ("resume", "", "ready"),
        ("act", "Observar o céu", "paused"),
        ("resume", "", "paused"),
        ("resume", "", "paused"),
    ] {
        let a = json!({"id":Id::new_v4(),"revision":state["revision"],"version":state["version"],"seq":state["seq"],"kind":kind,"confirmed":true,"text":text});
        let res = client
            .post(&path)
            .header("x-session", who.to_string())
            .json(&a)
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), S::OK);
        for _ in 0..100 {
            state = get().await;
            if state["phase"] != "running" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(state["phase"], phase, "{kind} {state}");
        assert!(!state.to_string().contains("sentinelaSecreta"));
        if phase == "hidden" {
            assert!(state["roll"].is_null());
        }
        if kind == "reveal" {
            faces = state["roll"]["faces"].clone();
            assert_eq!(faces.as_array().unwrap().len(), 2);
        }
        if kind == "open" {
            snapshot = Some(state.clone());
        } else if let Some(before) = &snapshot {
            let mut expected = before["turns"].clone();
            expected[0]["recoverable"] = json!(kind == "cancel");
            assert_eq!(state["turns"], expected);
            for key in ["world", "journal", "people", "place"] {
                assert_eq!(state[key], before[key]);
            }
            let rows: i64 = query_scalar("select count(*) from memories where c=$1 and turn>1")
                .bind(c)
                .fetch_one(&p)
                .await
                .unwrap();
            assert_eq!(rows, 0);
            assert_eq!(
                hits.load(Ordering::SeqCst),
                if kind == "act" { 2 } else { 3 }
            );
            if kind == "cancel" {
                assert!(state["action"].is_null());
                snapshot = None;
            } else {
                assert_eq!(state["action"], "Observar");
                assert_eq!(state["failure"], "repeated");
            }
        } else if kind == "resume" {
            assert_eq!(state["turns"][1]["roll"]["faces"], faces)
        }
    }
    assert_eq!(state["failure"], "quota");
    assert_eq!(hits.load(Ordering::SeqCst), 8);
    let mut h = HeaderMap::new();
    h.insert("x-session", who.to_string().parse().unwrap());
    let history = replay(State(p.clone()), h, Path(c)).await.unwrap().0;
    state["turns"][1]
        .as_object_mut()
        .unwrap()
        .remove("recoverable");
    assert_eq!(history["history"][1]["scene"], state["turns"][1]);
    p.close().await;
    query(&format!("drop schema {schema} cascade"))
        .execute(&db)
        .await
        .unwrap();
}
#[tokio::test]
#[ignore = "requires disposable TEST_DATABASE_URL"]
async fn memory_privacy() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let db = PgPool::connect(&url).await.unwrap();
    let schema = format!("test_{}", Id::new_v4().simple());
    query(&format!("create schema {schema}"))
        .execute(&db)
        .await
        .unwrap();
    let search = format!("{schema},public");
    let opt = url
        .parse::<PgConnectOptions>()
        .unwrap()
        .options([("search_path", &search)]);
    let p = PgPool::connect_with(opt).await.unwrap();
    sqlx::raw_sql(include_str!("../../schema.sql"))
        .execute(&p)
        .await
        .unwrap();
    let who = Id::new_v4();
    let c = Id::new_v4();
    let actor = Id::new_v4();
    query("insert into campaigns(id,owner,config) values($1,$2,$3)")
        .bind(c)
        .bind(who)
        .bind(json!({"participants":[],"audience":"adulto"}))
        .execute(&p)
        .await
        .unwrap();
    query("insert into actors(c,id) values($1,$2)")
        .bind(c)
        .bind(actor)
        .execute(&p)
        .await
        .unwrap();
    query("insert into sheets values($1,$2,$3)")
        .bind(c)
        .bind(actor)
        .bind(json!({"name":"Lua","skills":["Equilíbrio"],"role":"Guia","gold":99,"level":1,"hp":10,"max":10,"conditions":[],"system":"D20","stats":[10,10,10,10,10,10]}))
        .execute(&p)
        .await
        .unwrap();
    query("insert into events(c,seq,kind,payload) select id,1,'configured',jsonb_build_object('config',config,'item',null) from campaigns").execute(&p).await.unwrap();
    let book = story::sample(false);
    query("insert into dossiers(c,mock,version,input,destination,revision,model,state,parts,batch,lease,expires) values($1,false,1,'{}','',gen_random_uuid(),'mestre','ready',$2,gen_random_uuid(),gen_random_uuid(),now())").bind(c).bind(&book).execute(&p).await.unwrap();
    let mut turns = vec![
        json!({"place":"Farol","action":"Teo guarda a ametista","target":0,"before":0,"after":0,"speaker":"Lia","text":"Guardo o segredo."}),
    ];
    for n in 1..9 {
        turns.push(json!({"place":"Farol","action":format!("outra frase {n}"),"target":0,"before":0,"after":0,"speaker":"Lia","text":format!("outra resposta {n}")}))
    }
    turns[4]["action"] = json!(format!("{} sinalperdido", "bússola ".repeat(120)));
    turns.push(json!({"place":"Praça","speaker":"Teo","text":"Oi","action":"segredo legado"}));
    let g = json!({"serial":1,"book":book,"turns":turns,"phase":"ready","at":1,"found":[],"child":false});
    query("insert into scenes(c,mock,seq,game) values($1,false,1,$2)")
        .bind(c)
        .bind(g)
        .execute(&p)
        .await
        .unwrap();
    let logs = Arc::new(std::sync::Mutex::new(Vec::new()));
    let chat = logs.clone();
    let emb = logs.clone();
    let base=serve(Router::new().route("/embeddings",post(move|Json(body):Json<Value>|async move{
 let input=body["input"].as_array().unwrap();assert!(input.len()<=9);
 let rows:Vec<_>=input.iter().enumerate().map(|(i,s)|json!({"index":i,"embedding":if s.to_string().contains("ametista")||s.to_string().contains("pedra"){vec![1.,0.]}else{vec![0.,1.]}})).collect();
 emb.lock().unwrap().push(body);
 Json(json!({"data":rows}))
 })).route("/chat/completions",post(move|Json(body):Json<Value>|async move{
 let talk=body["model"]=="ator";
 chat.lock().unwrap().push(body);
 let answer=json!({"kind":if talk{"talk"}else{"move"},"text":"Olá!"});
 Json(json!({"choices":[{"message":{"content":answer.to_string()}}]}))
 }))).await;
    let mut cfg = provider::fixture(&base);
    cfg.embedding = "vec".into();
    cfg.embed_limit = 5;
    let api = serve(
        scene::routes()
            .layer(Extension(Arc::new(cfg)))
            .with_state(p.clone()),
    )
    .await;
    let path = format!("{api}/api/campaigns/{c}/scene");
    let client = reqwest::Client::new();
    let get = || async {
        client
            .get(&path)
            .header("x-session", who.to_string())
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap()
    };
    let mut state = get().await;
    assert_eq!(state["legacy"], true);
    let enabled = state["vectors"]["available"] == true;
    if std::env::var_os("EXPECT_VECTOR").is_some() {
        assert!(enabled)
    }
    for (kind, target, text) in [
        ("presence", Some(1), ""),
        ("talk", Some(1), "Oi Teo"),
        ("act", None, "Caminhar"),
        ("talk", Some(0), "Qual pedra?"),
        ("talk", Some(0), "ametista"),
        ("talk", Some(0), "sinalperdido"),
        ("talk", Some(0), "tempestade desconhecida"),
        ("talk", Some(0), "fim"),
    ] {
        logs.lock().unwrap().clear();
        let a = json!({"id":Id::new_v4(),"revision":state["revision"],"version":state["version"],"seq":state["seq"],"kind":kind,"target":target,"confirmed":true,"embed":true,"text":text});
        let r = client
            .post(&path)
            .header("x-session", who.to_string())
            .json(&a)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), S::OK);
        for _ in 0..100 {
            state = get().await;
            if state["phase"] != "running" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(state["phase"], "ready", "{state}");
        let calls = logs.lock().unwrap();
        if kind == "presence" {
            assert!(calls.is_empty());
            continue;
        }
        if kind == "talk" {
            assert_eq!(calls.last().unwrap()["model"], "ator");
            if target == Some(1) {
                assert!(!format!("{calls:?}").contains("ametista"));
                assert!(!format!("{calls:?}").contains("segredo legado"))
            } else if text == "sinalperdido" {
                assert!(
                    calls
                        .last()
                        .unwrap()
                        .to_string()
                        .matches("sinalperdido")
                        .count()
                        > 1
                        && calls.last().unwrap().to_string().contains("bússola")
                );
            } else if text == "tempestade desconhecida" || text == "fim" {
                assert_eq!(calls.len(), 1);
                assert_eq!(state["vectors"]["last"], "text");
                assert!(!calls.last().unwrap().to_string().contains("outra resposta"));
                continue;
            } else if enabled || text == "ametista" {
                assert!(
                    calls
                        .last()
                        .unwrap()
                        .to_string()
                        .contains("Teo guarda a ametista"),
                    "{calls:?}"
                )
            }
            if enabled {
                assert_eq!(state["vectors"]["last"], "hybrid")
            }
        }
    }
    p.close().await;
    query(&format!("drop schema {schema} cascade"))
        .execute(&db)
        .await
        .unwrap();
}

#[tokio::test]
async fn embedding_failures() {
    let base=serve(Router::new()
 .route("/mixed/embeddings",post(||async{Json(json!({"data":[{"index":0,"embedding":[1.,2.]},{"index":1,"embedding":[1.]}]}))}))
 .route("/zero/embeddings",post(||async{Json(json!({"data":[{"index":0,"embedding":[0.]}]}))}))
 .route("/missing/embeddings",post(||async{S::NOT_FOUND}))
 .route("/slow/embeddings",post(||async{tokio::time::sleep(Duration::from_secs(4)).await}))
 ).await;
    for (route, count) in [("mixed", 2), ("zero", 1), ("missing", 1), ("slow", 1)] {
        let mut cfg = provider::fixture(&format!("{base}/{route}"));
        cfg.embedding = "vector".into();
        assert!(cfg.embed(&vec!["teste".to_string(); count]).await.is_none())
    }
}

#[test]
fn hears_name_without_granting_presence() {
    let mut g = json!({"book":story::sample(false),"found":[],"turns":[],"at":0,"present":0,"target":0,"action":"Você conhece Teo?"});
    let response = json!({"kind":"talk","text":"Quem é Teo?"});
    assert!(turn::accept(&mut g, response, &Value::Null).is_ok());
    assert_eq!(g["present"], 0);
    assert_eq!(g["turns"][0]["target"], 0);
    assert!(turn::accept(&mut g, json!({"kind":"talk","text":"Oi"}), &Value::Null).is_err());
}
#[tokio::test]
async fn slow_adventure() {
    let base = serve(Router::new().route(
        "/chat/completions",
        post(|| async {
            tokio::time::sleep(Duration::from_millis(1200)).await;
            Json(json!({"choices":[{"message":{"content":"{}"}}]}))
        }),
    ))
    .await;
    let cfg = provider::fixture(&base);
    assert_eq!(
        cfg.dossier("test".into(), cfg.timeout, &Default::default())
            .await
            .err(),
        Some("timeout")
    );
    assert_eq!(
        cfg.dossier("test".into(), 3, &Default::default())
            .await
            .unwrap()
            .text
            .as_deref(),
        Some("{}")
    );
}

#[test]
fn unlimited_dossier_only() {
    let cfg = Config::read(|k| {
        if k == "DOSSIE_DAILY_LIMIT" {
            "unlimited".into()
        } else {
            String::new()
        }
    });
    assert!(cfg.error.is_none());
    assert_eq!(cfg.budget, -1);
    assert_eq!(cfg.limit, 10);
    assert_eq!(cfg.scene_budget, 50);
}
#[tokio::test]
#[ignore = "requires disposable TEST_DATABASE_URL"]
async fn payment_replay() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let db = PgPool::connect(&url).await.unwrap();
    let schema = format!("test_{}", Id::new_v4().simple());
    query(&format!("create schema {schema}"))
        .execute(&db)
        .await
        .unwrap();
    let opt = url
        .parse::<PgConnectOptions>()
        .unwrap()
        .options([("search_path", &schema)]);
    let p = PgPool::connect_with(opt).await.unwrap();
    sqlx::raw_sql(include_str!("../../schema.sql"))
        .execute(&p)
        .await
        .unwrap();
    let who = Id::new_v4();
    let c = Id::new_v4();
    let actor = Id::new_v4();
    query("insert into campaigns(id,owner,config) values($1,$2,$3)")
        .bind(c)
        .bind(who)
        .bind(json!({"participants":[{"name":"Lua","role":"player"}],"audience":"adulto"}))
        .execute(&p)
        .await
        .unwrap();
    query("insert into actors(c,id) values($1,$2)")
        .bind(c)
        .bind(actor)
        .execute(&p)
        .await
        .unwrap();
    query("insert into sheets values($1,$2,$3)")
        .bind(c)
        .bind(actor)
        .bind(json!({"name":"Lua","skills":["Equilíbrio"],"role":"Guia","gold":99,"level":1,"hp":10,"max":10,"conditions":[],"system":"D20","stats":[10,10,10,10,10,10]}))
        .execute(&p)
        .await
        .unwrap();
    query("insert into events(c,seq,kind,payload) select id,1,'configured',jsonb_build_object('config',config,'item',null) from campaigns").execute(&p).await.unwrap();
    let book = story::sample(false);
    let turns = json!([{"place":"Farol","text":"Investigação","clue":book[3][0]["hint"],"options":[]},{"place":"Praça","text":"Investigação","clue":book[3][1]["hint"],"options":[]}]);
    let g = json!({"book":book,"serial":1,"phase":"ready","child":false,"found":[0,1],"present":0,"at":0,"turns":turns});
    query("insert into dossiers(c,mock,version,input,destination,revision,model,state,parts,batch,lease,expires) values($1,false,1,'{}','',gen_random_uuid(),'mestre','ready',$2,gen_random_uuid(),gen_random_uuid(),now())").bind(c).bind(&book).execute(&p).await.unwrap();
    query("insert into scenes(c,mock,seq,game) values($1,false,0,$2)")
        .bind(c)
        .bind(g)
        .execute(&p)
        .await
        .unwrap();
    query("update campaigns set version=2 where id=$1")
        .bind(c)
        .execute(&p)
        .await
        .unwrap();
    query("insert into events(c,seq,kind,payload) select c,2,'sheet',jsonb_build_object('sheet',body) from sheets where c=$1").bind(c).execute(&p).await.unwrap();
    let base=serve(Router::new().route("/chat/completions",post(||async{
 let response=json!({"kind":"look","text":"O grupo entregou o instrumento e os moradores confirmaram a entrega.","resolved":true});
 Json(json!({"choices":[{"message":{"content":response.to_string()}}]}))
 }))).await;
    let cfg = provider::fixture(&base);
    let api = serve(
        scene::routes()
            .layer(Extension(Arc::new(cfg)))
            .with_state(p.clone()),
    )
    .await;
    let path = format!("{api}/api/campaigns/{c}/scene");
    let client = reqwest::Client::new();
    let get = || async {
        client
            .get(&path)
            .header("x-session", who.to_string())
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap()
    };
    let mut s = get().await;
    for k in ["accept", "solve", "approve", "pay"] {
        let a = json!({"id":Id::new_v4(),"revision":s["revision"],"version":s["version"],"seq":s["seq"],"kind":k,"target":0,"confirmed":true,"text":if k=="solve"{"Entrego o instrumento"}else{""}});
        for _ in 0..2 {
            assert_eq!(
                client
                    .post(&path)
                    .header("x-session", who.to_string())
                    .json(&a)
                    .send()
                    .await
                    .unwrap()
                    .status(),
                S::OK,
                "{k} {s}"
            );
        }
        for _ in 0..100 {
            s = get().await;
            if s["phase"] != "running" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
    let mut h = HeaderMap::new();
    h.insert("x-session", who.to_string().parse().unwrap());
    let now = show(State(p.clone()), h.clone(), Path(c)).await.unwrap().0;
    assert_eq!(now["sheet"]["gold"], 109);
    assert_eq!(now, replay(State(p.clone()), h, Path(c)).await.unwrap().0);
    assert!(!now.to_string().contains("Névoa musical"));
    p.close().await;
    query(&format!("drop schema {schema} cascade"))
        .execute(&db)
        .await
        .unwrap();
}
#[tokio::test]
#[ignore = "requires disposable TEST_DATABASE_URL"]
async fn incremental_recovery() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let db = PgPool::connect(&url).await.unwrap();
    let schema = format!("test_{}", Id::new_v4().simple());
    query(&format!("create schema {schema}"))
        .execute(&db)
        .await
        .unwrap();
    let opt = url
        .parse::<PgConnectOptions>()
        .unwrap()
        .options([("search_path", &schema)]);
    let p = PgPool::connect_with(opt).await.unwrap();
    sqlx::raw_sql(include_str!("../../schema.sql"))
        .execute(&p)
        .await
        .unwrap();
    let who = Id::new_v4();
    let c = Id::new_v4();
    let actor = Id::new_v4();
    query("insert into campaigns(id,owner,config) values($1,$2,$3)")
        .bind(c)
        .bind(who)
        .bind(json!({"participants":[],"audience":"adulto"}))
        .execute(&p)
        .await
        .unwrap();
    query("insert into actors(c,id) values($1,$2)")
        .bind(c)
        .bind(actor)
        .execute(&p)
        .await
        .unwrap();
    query("insert into sheets values($1,$2,$3)")
        .bind(c)
        .bind(actor)
        .bind(json!({"name":"Lua","skills":[],"role":"Guia","gold":99,"notes":"privado"}))
        .execute(&p)
        .await
        .unwrap();
    query("insert into events(c,seq,kind,payload) select id,1,'configured',jsonb_build_object('config',config,'item',null) from campaigns").execute(&p).await.unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let base=serve(Router::new().route("/chat/completions",post(move|Json(body):Json<Value>|{
 let i=count.fetch_add(1,Ordering::SeqCst);
 async move{
 if i<4{return S::BAD_GATEWAY.into_response()}
 let i=i-3;
 let prompt=body["messages"][0]["content"].as_str().unwrap();
 let template=prompt.lines().last().unwrap().strip_prefix("Formato: ").unwrap();
 let v:Value=serde_json::from_str(template).unwrap();
 if i==1{assert_eq!(v.as_object().unwrap().len(),4)}
 if i==2||i==3{assert_eq!(v.as_object().unwrap().len(),2)}
 if i==4{assert!(v.get("/0/goal").is_some())}
 let shape=&body["response_format"]["json_schema"]["schema"];
 assert_eq!(shape["properties"].as_object().unwrap().len(),v.as_object().unwrap().len());
 if i==5{assert_eq!(v.as_object().unwrap().len(),1);assert!(v.get("/0/when").is_some());assert!(prompt.contains("tipo_invalido"))}
 if i==7||i==8{assert_eq!(v.as_object().unwrap().len(),1);}
 let template=if i==4{json!({"/0/goal":v["/0/goal"],"/0/when":false}).to_string()}else if i==6{json!({"unexpected":"segredo_simulado"}).to_string()}else{template.to_owned()};
 assert_eq!(body["stream"],true);
 let reason=if i==1{"length"}else{"stop"};
 if i!=2 {
    let event=json!({"choices":[{"finish_reason":reason,"delta":{"content":template}}],"usage":{"prompt_tokens":10,"completion_tokens":20}});
    return ([("content-type","text/event-stream")],format!("data: {event}\n\ndata: [DONE]\n\n")).into_response()
 }
 // A provider may ignore stream=true and return a single completion.
 Json(json!({"choices":[{"finish_reason":reason,"message":{"content":template}}],"usage":{"prompt_tokens":10,"completion_tokens":20}})).into_response()
 }
 }))).await;
    let client = reqwest::Client::new();
    let mut batch = Value::Null;
    for phase in 0..4 {
        let mut cfg = provider::fixture(&base);
        cfg.incremental = true;
        cfg.streaming = true;
        cfg.dossier_retries = if phase == 0 { 1 } else { 2 };
        cfg.budget = if phase == 2 { 6 } else { -1 };
        let revision = cfg.revision;
        let cfg = Arc::new(cfg);
        if phase == 3 {
            // Startup must leave a paused job alone, even with a larger budget.
            dossier::recover(&p, cfg.clone()).await.unwrap();
            let status = || async {
                query_scalar::<_, String>("select state from dossiers where c=$1")
                    .bind(c)
                    .fetch_one(&p)
                    .await
                    .unwrap()
            };
            assert_eq!(status().await, "paused");
            // Simulate the old process exiting with an active, expired batch.
            query("update dossiers set state='running',batch_started=now()-interval '1 minute' where c=$1").bind(c).execute(&p).await.unwrap();
            let mut expired = provider::fixture(&base);
            expired.total = 1;
            dossier::recover(&p, Arc::new(expired)).await.unwrap();
            for _ in 0..100 {
                if status().await == "paused" {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            assert_eq!(status().await, "paused");
            let failure: String = query_scalar("select failure from dossiers where c=$1")
                .bind(c)
                .fetch_one(&p)
                .await
                .unwrap();
            assert_eq!(failure, "total_timeout");
            query(
                "update dossiers set state='running',batch_started=now(),failure=null where c=$1",
            )
            .bind(c)
            .execute(&p)
            .await
            .unwrap();
            dossier::recover(&p, Arc::new(provider::fixture("http://other.invalid")))
                .await
                .unwrap();
            assert_eq!(calls.load(Ordering::SeqCst), 6);
            dossier::recover(&p, cfg.clone()).await.unwrap();
            dossier::recover(&p, cfg.clone()).await.unwrap();
        }
        let api = serve(
            dossier::routes()
                .layer(Extension(cfg))
                .with_state(p.clone()),
        )
        .await;
        let path = format!("{api}/api/campaigns/{c}/dossier");
        let id = Id::new_v4();
        let a = json!({"id":id,"version":1,"revision":revision,"confirmed":true,"batch":batch,"action":if phase==0{"start"}else{"resume"}});
        batch = json!(id);
        for _ in 0..if phase == 3 { 0 } else { 2 } {
            assert_eq!(
                client
                    .post(&path)
                    .header("x-session", who.to_string())
                    .json(&a)
                    .send()
                    .await
                    .unwrap()
                    .status(),
                S::OK
            );
        }
        let mut state = Value::Null;
        let mut saw_split = false;
        for _ in 0..500 {
            state = client
                .get(&path)
                .header("x-session", who.to_string())
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            assert!(!state.to_string().contains("Farol"));
            if state["failure"] == "split_invalid" {
                assert_eq!(
                    state["issues"],
                    json!({"/1/goal":"ausente","/1/when":"ausente"})
                );
                assert!(!state.to_string().contains("segredo_simulado"));
                saw_split = true;
            }
            if phase == 1 && state["state"] == "running" && state["retry"] == 1 {
                let stop = json!({"id":Id::new_v4(),"version":1,"revision":revision,"confirmed":true,"batch":batch,"action":"stop"});
                state = client
                    .post(&path)
                    .header("x-session", who.to_string())
                    .json(&stop)
                    .send()
                    .await
                    .unwrap()
                    .json()
                    .await
                    .unwrap();
                break;
            }
            if state["state"] != "running" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        if phase == 0 {
            assert_eq!(state["state"], "paused");
            assert_eq!(state["failure"], "gateway");
            assert_eq!(calls.load(Ordering::SeqCst), 2);
        } else if phase == 1 {
            assert_eq!(state["failure"], "stopped");
            tokio::time::sleep(Duration::from_millis(2150)).await;
            assert_eq!(calls.load(Ordering::SeqCst), 3);
        } else if phase == 2 {
            assert_eq!(state["failure"], "quota", "{state}");
            assert_eq!(state["piece"], 1);
            assert_eq!(state["pieces"], 2);
        } else {
            assert_eq!(state["state"], "ready", "{state}");
            assert!(saw_split);
            assert_eq!(calls.load(Ordering::SeqCst), 22);
            let parts: Value = query_scalar("select parts from dossiers where c=$1")
                .bind(c)
                .fetch_one(&p)
                .await
                .unwrap();
            assert_eq!(parts, story::sample(false));
        }
    }
    p.close().await;
    query(&format!("drop schema {schema} cascade"))
        .execute(&db)
        .await
        .unwrap();
}

#[tokio::test]
async fn streaming_dossier() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut cfg = provider::fixture(&format!("http://{}", listener.local_addr().unwrap()));
    cfg.streaming = true;
    cfg.idle = 1;
    let server = tokio::spawn(async move {
        for i in 0..4 {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = vec![0; 4096];
            let n = socket.read(&mut request).await.unwrap();
            assert!(String::from_utf8_lossy(&request[..n]).contains("\"stream\":true"));
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n").await.unwrap();
            for word in ["Lua", " e ", "sol"] {
                let line = format!(
                    "data: {}\r\n\r\n",
                    json!({"choices":[{"delta":{"content":word}}]})
                );
                socket.write_all(&line.as_bytes()[..11]).await.unwrap();
                socket.write_all(&line.as_bytes()[11..]).await.unwrap();
                if i == 0 {
                    tokio::time::sleep(Duration::from_millis(420)).await;
                }
                if i == 1 {
                    for _ in 0..6 {
                        tokio::time::sleep(Duration::from_millis(200)).await;
                        let _ = socket.write_all(b": ping\n\n").await;
                    }
                    break;
                }
            }
            if i == 0 || i == 2 {
                let finish = if i == 0 { "stop" } else { "length" };
                socket.write_all(format!("data: {}\n\ndata: [DONE]\n\n",json!({"choices":[{"finish_reason":finish}],"usage":{"completion_tokens":3}})).as_bytes()).await.unwrap();
            }
        }
    });
    let signal = std::sync::atomic::AtomicU64::new(0);
    let a = cfg.dossier("test".into(), 1, &signal).await.unwrap();
    assert_eq!(a.text.as_deref(), Some("Lua e sol"));
    assert_eq!(a.output, Some(3));
    assert_eq!(
        cfg.dossier("test".into(), 1, &signal).await.err(),
        Some("idle_timeout")
    );
    assert!(
        cfg.dossier("test".into(), 1, &signal)
            .await
            .unwrap()
            .truncated
    );
    assert_eq!(
        cfg.dossier("test".into(), 1, &signal).await.err(),
        Some("truncated")
    );
    server.await.unwrap();
}

#[tokio::test]
async fn schema_refusal_uses_next_authorized_attempt() {
    let hits = Arc::new(AtomicUsize::new(0));
    let count = hits.clone();
    let base = serve(Router::new().route(
        "/chat/completions",
        post(move |Json(body): Json<Value>| {
            let n = count.fetch_add(1, Ordering::SeqCst);
            async move {
                if n < 2 {
                    assert_eq!(body["response_format"]["type"], "json_schema");
                    if n == 0 {
                        return (S::BAD_REQUEST, "invalid model").into_response();
                    }
                    return (S::UNPROCESSABLE_ENTITY, "unsupported response_format")
                        .into_response();
                }
                assert!(body.get("response_format").is_none());
                Json(json!({"choices":[{"message":{"content":"{}"}}]})).into_response()
            }
        }),
    ))
    .await;
    let cfg = provider::fixture(&base);
    let prompt = || provider::Prompt {
        text: "teste",
        schema: Some(chunks::Draft::new(1).schema()),
    };
    let activity = Default::default();
    assert_eq!(
        cfg.dossier(prompt(), 3, &activity).await.err(),
        Some("refused")
    );
    assert_eq!(
        cfg.dossier(prompt(), 3, &activity).await.err(),
        Some("schema_refused")
    );
    assert_eq!(hits.load(Ordering::SeqCst), 2);
    assert!(cfg.dossier(prompt(), 3, &activity).await.is_ok());
    assert_eq!(hits.load(Ordering::SeqCst), 3);
}

fn bakery() -> (Value, usize) {
    let mut g = json!({"book":story::sample(false),"turns":[{"place":"Farol"}],"at":0,"phase":"ready","present":0,"found":[],"action":"Procuro uma padaria"});
    progress::init(&mut g, &json!(1));
    let id = g["book"][4]["places"].as_array().unwrap().len();
    let p = world::catalog(&g).unwrap();
    world::expand(&mut g, &p).unwrap();
    (g, id)
}

#[test]
fn bakery_presence_and_private_talk() {
    let (mut g, id) = bakery();
    assert!(progress::command(&mut g, "travel", Some(1), "").is_err());
    assert_eq!(
        progress::command(&mut g, "travel", Some(id), "").unwrap(),
        Some(false)
    );
    let residents = memory::present_all(&g);
    assert_eq!(residents.len(), 2);
    assert_eq!(residents[1]["name"], "Davi");
    let mut alone = g.clone();
    alone["present"] = Value::Null;
    assert!(memory::present_all(&alone).is_empty());
    alone.as_object_mut().unwrap().remove("present");
    assert!(memory::legacy(&alone));
    assert!(memory::present_all(&alone).is_empty());
    g["target"] = json!(0);
    g["action"] = json!("Um segredo");
    let reply = turn::mock(&g);
    assert!(turn::accept(&mut g, reply, &Value::Null).is_err());
    g["target"] = residents[1]["id"].clone();
    let reply = turn::mock(&g);
    turn::accept(&mut g, reply, &Value::Null).unwrap();
    assert_eq!(g["turns"][2]["speaker"], "Davi");
    for (i, person) in residents.iter().enumerate() {
        assert_eq!(
            memory::heard(&g["turns"][2], person["id"].as_u64().unwrap() as usize),
            i == 1
        );
    }
    assert_eq!(memory::present(&g).unwrap(), residents[0]);
    progress::command(&mut g, "travel", Some(0), "").unwrap();
    assert_eq!(g["at"], 0);
    let both = json!([residents[0]["id"], residents[1]["id"]]);
    assert_eq!(g["turns"][1]["after"], both);
    assert_eq!(g["turns"][3]["before"], both);
    progress::command(&mut g, "travel", Some(id), "").unwrap();
    assert_eq!(memory::present_all(&g), residents);
}

#[test]
fn bakery_optional_quest_paid_once() {
    let (mut g, id) = bakery();
    let q = g["book"][2].as_array().unwrap().len() - 1;
    let n = g["book"][3].as_array().unwrap().len();
    g["found"] = json!([n - 2, n - 1]);
    for i in n - 2..n {
        let hint = g["book"][3][i]["hint"].clone();
        g["turns"]
            .as_array_mut()
            .unwrap()
            .push(json!({"clue":hint}));
    }
    progress::command(&mut g, "travel", Some(id), "").unwrap();
    for k in ["decline", "accept", "solve"] {
        progress::command(&mut g, k, Some(q), "Entrego a farinha").unwrap();
    }
    let reply = turn::mock(&g);
    turn::accept(&mut g, reply, &Value::Null).unwrap();
    progress::command(&mut g, "approve", None, "").unwrap();
    progress::command(&mut g, "pay", Some(q), "").unwrap();
    assert!(progress::command(&mut g, "pay", Some(q), "").is_err());
    assert_eq!(g["journal"]["gold"], 11);
    progress::command(&mut g, "quit", None, "").unwrap();
    assert!(progress::command(&mut g, "travel", Some(0), "").is_err());
}

#[test]
fn repetition_preserves_action_and_effects() {
    let mut g =
        json!({"book":story::sample(false),"child":false,"found":[],"at":0,"action":"","turns":[]});
    let proposal = json!({"kind":"look","text":"Íris está aqui."});
    turn::accept(&mut g, proposal.clone(), &Value::Null).unwrap();
    g["action"] = json!("Observar");
    let prior = g.clone();
    assert_eq!(
        turn::accept(
            &mut g,
            json!({"kind":"look","text":"  ÍRIS—está   aqui!","appearance":"ausente"}),
            &Value::Null
        ),
        Err("repeated")
    );
    assert_eq!(g, prior);
    turn::accept(
        &mut g,
        json!({"kind":"look","text":"Íris está aqui.","appearance":"Íris"}),
        &Value::Null,
    )
    .unwrap();
    assert_eq!(g["turns"][1]["kind"], "appearance");
    g["target"] = json!(0);
    g["action"] = json!("Olá");
    turn::accept(
        &mut g,
        json!({"kind":"talk","text":"Íris está aqui."}),
        &Value::Null,
    )
    .unwrap();
    g["action"] = json!("Investigar os arredores");
    turn::accept(&mut g, proposal.clone(), &Value::Null).unwrap();
    assert_eq!(g["phase"], "confirm");
    turn::apply(&mut g);
    turn::finish(&mut g);
    assert!(g["turns"][3]["clue"].is_string());
    g["action"] = json!("Caminhar até o próximo local");
    turn::accept(&mut g, proposal, &Value::Null).unwrap();
    assert_eq!(g["at"], 1);
}

#[test]
fn repetition_window_and_similarity() {
    let mut g = json!({"book":story::sample(false),"at":0,"turns":[]});
    let look = |text: &str| json!({"place":"Farol","kind":"look","origin":"gm","text":text});
    let line = "A luz da lua atravessa a janela de madeira e desenha um círculo no chão antigo da pequena sala azul";
    g["turns"] = json!([look(line)]);
    assert!(continuity::repeated(&g, &line.replace("azul", "verde")));
    // 17 shared trigrams in a union of 20, exactly at the 85% threshold.
    assert!(continuity::repeated(
        &g,
        &line.replace("azul", "verde clara")
    ));
    assert!(!continuity::repeated(
        &g,
        &line.replace("azul", "verde muito clara")
    ));
    assert!(!continuity::repeated(
        &g,
        &line.replace("desenha um círculo", "mostra uma sombra")
    ));
    assert!(!continuity::repeated(&g, line.trim_end_matches(" azul")));
    g["turns"] = json!([look("Zero"),{"place":"Farol","text":"Um","action":"Observo"},look("Dois"),look("Três")]);
    for kind in [
        "appearance",
        "result",
        "search",
        "talk",
        "discovery",
        "intervention",
    ] {
        g["turns"]
            .as_array_mut()
            .unwrap()
            .push(json!({"place":"Farol","origin":"gm","kind":kind,"text":"Ignorar"}));
    }
    assert!(!continuity::repeated(&g, "Ignorar"));
    assert!(!continuity::repeated(&g, "Zero"));
    assert!(continuity::repeated(&g, "Um"));
    g["turns"]
        .as_array_mut()
        .unwrap()
        .push(json!({"place":"Farol","from":"Praia","kind":"result"}));
    assert!(!continuity::repeated(&g, "Três"));
}
#[test]
fn sensory_focus() {
    assert_eq!(
        turn::intent(&json!({"action":"Sigo o cheiro de canela"})),
        "look"
    );
    assert_eq!(turn::intent(&json!({"action":"Sigo até a praça"})), "move");
    let mut g = json!({"book":story::sample(false),"at":0,"present":0,"turns":[],"found":[],"child":false,"action":"Sigo o cheiro de canela"});
    for text in [
        "A chuva cai. Uma lanterna brilha perto da janela. Cheiro de canela.",
        "A janela treme com a chuva e a lanterna pisca. Há canela no ar.",
    ] {
        let t = json!({"place":turn::place(&g),"text":text,"kind":"look","origin":"gm","action":"Olho"});
        g["turns"].as_array_mut().unwrap().push(t);
    }
    let p = turn::prompt(
        &g,
        &json!({}),
        &json!({}),
        &json!([{"turn":2,"text":"cópia recente"},{"turn":1,"text":"outra cópia"}]),
    );
    assert!(!p.contains("cópia"));
    assert!(p.contains("origem"));
    let reply = |s: &str| json!({"kind":"look","text":s,"risk":false});
    assert_eq!(
        turn::accept(
            &mut g,
            reply("A lanterna balança, a canela perfuma o ar e a chuva escorre pela janela."),
            &Value::Null
        )
        .err(),
        Some("repeated")
    );
    assert!(
        turn::accept(
            &mut g,
            reply("A canela vem do forno sob a janela. A lanterna apaga com a chuva."),
            &Value::Null
        )
        .is_ok()
    );
}

#[test]
fn object_evidence_is_local_and_from_narrator() {
    let mut g = json!({"book":story::sample(false),"at":0,"present":0,"turns":[],"found":[],"child":false,"action":"Abro o cofre"});
    let place = turn::place(&g);
    g["turns"] = json!([
        {"place":place,"origin":"gm","text":"O cofre tem um lacre."},
        {"place":place,"origin":"npc","speaker":"Eva","text":"O cofre está vazio."},
        {"place":place,"action":"Destruo o cofre","text":"Nada acontece."}
    ]);
    for _ in 0..6 {
        g["turns"]
            .as_array_mut()
            .unwrap()
            .push(json!({"place":place,"text":"Silêncio."}));
    }
    let prompt = |g: &Value| {
        turn::prompt(
            g,
            &json!({}),
            &json!({}),
            &json!([{"turn":2,"text":"Lembrança antiga"}]),
        )
    };
    let p = prompt(&g);
    assert!(p.contains("lacre") && p.contains("Lembrança antiga"));
    assert!(!p.contains("vazio") && !p.contains("Destruo"));
    g["turns"][3]["kind"] = json!("move");
    assert!(!prompt(&g).contains("lacre"));
}

#[test]
fn pace_matrix() {
    for (state, full, balanced, concise) in [
        (json!({"action":""}), (400, 700), (266, 466), (133, 233)),
        (
            json!({"action":"Vou","effect":{"from":"A","place":"B"}}),
            (150, 350),
            (100, 233),
            (50, 116),
        ),
        (
            json!({"action":"Vou","effect":{"from":"A","place":"B"},"turns":[{"place":"B"}]}),
            (100, 200),
            (66, 133),
            (33, 66),
        ),
        (
            json!({"action":"Investigo","clue":"Sinal","roll":{"outcome":"Sucesso"}}),
            (250, 500),
            (166, 333),
            (83, 166),
        ),
        (
            json!({"action":"Investigo"}),
            (100, 250),
            (66, 166),
            (33, 83),
        ),
        (
            json!({"action":"Vou ao porto"}),
            (100, 200),
            (66, 133),
            (33, 66),
        ),
        (
            json!({"action":"Abro a porta"}),
            (40, 100),
            (26, 66),
            (13, 33),
        ),
        (json!({"action":"Onde fica?"}), (10, 60), (10, 60), (10, 60)),
        (
            json!({"action":"","target":0}),
            (10, 60),
            (10, 60),
            (10, 60),
        ),
    ] {
        for (style, words, city) in [
            ("immersive", full, (300, 500)),
            ("balanced", balanced, (200, 333)),
            ("concise", concise, (100, 166)),
        ] {
            let p = pace::select(&state, &json!({"narrativeStyle":style}), 4096);
            assert_eq!(p.words, words);
            let arrival = full == (150, 350);
            assert_eq!(p.city, arrival.then_some(city));
            assert_eq!(
                p.tokens,
                256 + 4 * if arrival { city.1 } else { words.1 } as u64
            );
        }
    }
    let p = pace::select(&json!({"action":""}), &json!({}), 512);
    assert_eq!((p.words, p.tokens), ((36, 64), 512));
}

#[test]
fn pace_limits() {
    for (target, kind, limit) in [(Value::Null, "look", 6000), (json!(0), "talk", 1500)] {
        for n in [limit, limit + 1] {
            let mut g = json!({"book":story::sample(false),"found":[],"turns":[],"at":0,"present":0,"target":target,"action":if target.is_null(){""}else{"Oi"}});
            let raw = json!({"kind":kind,"text":"á".repeat(n)});
            assert_eq!(turn::accept(&mut g, raw, &Value::Null).is_ok(), n == limit);
        }
    }
}

#[test]
fn pace_history() {
    let turns: Vec<_> = (0..7)
        .map(|i| json!({"action":i.to_string(),"note":"vento","text":"á".repeat(6000)}))
        .collect();
    let g = json!({"book":story::sample(false),"at":0,"action":"Olho","turns":turns});
    let prompt = turn::prompt(&g, &json!({}), &json!({}), &json!([]));
    let data: Value = serde_json::from_str(prompt.rsplit_once("Dados: ").unwrap().1).unwrap();
    let h = data["history"].as_array().unwrap();
    assert_eq!(h.len(), 6);
    assert_eq!(h[0]["action"], "1");
    assert_eq!(h[0]["note"], "vento");
    assert_eq!(
        h.iter()
            .map(|t| t["text"].as_str().unwrap().chars().count())
            .collect::<Vec<_>>(),
        [0, 0, 0, 0, 3000, 6000]
    );
    assert_eq!(g["turns"], json!(turns));
}

#[tokio::test]
async fn pace_truncated() {
    let hits = Arc::new(AtomicUsize::new(0));
    let count = hits.clone();
    let base=serve(Router::new().route("/chat/completions",post(move |Json(body):Json<Value>|{
        count.fetch_add(1,Ordering::SeqCst);
        async move {
            assert_eq!(body["max_tokens"],512);
            Json(json!({"choices":[{"finish_reason":"length","message":{"content":r#"{"kind":"look","text":"Uma luz."}"#}}]}))
        }
    }))).await;
    let cfg = provider::fixture(&base);
    let mut g = json!({"book":story::sample(false),"found":[],"turns":[],"at":0,"action":""});
    let result = scene::generate(&cfg, "prompt", false, 512, &mut (None, None))
        .await
        .and_then(|r| turn::accept(&mut g, r, &Value::Null));
    assert_eq!(result, Err("truncated"));
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    assert_eq!(g["turns"], json!([]));
}

#[test]
fn pace_observation_suffix() {
    let opening = format!(
        "A carta está lacrada. {} Agora a carta está aberta na mesa.",
        "á".repeat(5500)
    );
    let turn = |text: &str| json!({"place":"Farol","kind":"look","origin":"gm","text":text});
    let g = json!({"book":story::sample(false),"at":0,"action":"Abro a carta","turns":[turn(&opening),turn(&"é".repeat(5000)),turn(&"í".repeat(5000))]});
    let p = turn::prompt(
        &g,
        &Value::Null,
        &Value::Null,
        &json!([{"turn":1,"text":opening}]),
    );
    let data: Value = serde_json::from_str(p.rsplit_once("Dados: ").unwrap().1).unwrap();
    assert_eq!(p.matches("carta está aberta").count(), 1);
    let excerpt = data["earlierObservation"].as_str().unwrap().chars().count();
    assert!(excerpt <= 600);
    assert_eq!(
        excerpt
            + data["history"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t["text"].as_str().unwrap().chars().count())
                .sum::<usize>(),
        9000
    );
    assert_eq!(data["history"][2]["text"], "í".repeat(5000));
}

#[test]
fn pace_expansion_sentence() {
    for action in ["Procuro uma padaria", "Vou ao mercado"] {
        let g = json!({"book":story::sample(false),"at":0,"action":action,"turns":[]});
        let p = turn::prompt(&g, &Value::Null, &Value::Null, &Value::Null);
        assert!(p.contains("uma única frase curta em text"));
        if action.contains("padaria") {
            assert!(!p.contains("palavras"));
        }
    }
}

fn group_fixture() -> Value {
    let mut g = json!({"book":story::sample(false),"child":false,"at":0,"found":[],"turns":[],"action":"","serial":1});
    progress::init(&mut g, &json!(1));
    g["book"][4]["cast"] = json!([
        {"place":0,"name":"Lia","profile":"SEGREDO_A","motive":"PLANO_A"},
        {"place":0,"name":"Lia","profile":"SEGREDO_B","motive":"PLANO_B"},
        {"place":0,"name":"Ana"},{"place":1,"name":"Tom"}]);
    g
}

#[test]
fn group_plan() {
    let g = group_fixture();
    let text = "Uma luz ilumina a ponte.";
    for (speakers, count) in [
        (json!([0]), 1),
        (json!([0, 1]), 2),
        (json!([0, 1, 0]), 3),
        (json!([0, 1, "gm"]), 3),
        (json!([0, 0]), 0),
        (json!([0, 1, 2]), 0),
        (json!([0, 3]), 0),
        (json!([4]), 0),
        (json!(["gm"]), 0),
        (json!([0, "gm", 1]), 0),
        (json!("Lia"), 0),
        (json!([0, 1, 0, 1]), 0),
    ] {
        for limit in 1..=4 {
            let mut next = g.clone();
            let raw =
                json!({"kind":"look","text":text,"group":{"speakers":speakers,"publicScene":text}});
            let plan = group::accept_initial(
                &mut next,
                raw,
                &Value::Null,
                &pace::select(&g, &Value::Null, 2048),
                limit,
            )
            .unwrap();
            assert_eq!(next["turns"][0]["text"], text);
            assert_eq!(
                plan.map_or(0, |p| p.speakers.len()),
                count.min(limit as usize - 1),
                "{speakers}"
            );
        }
    }
}

#[test]
fn group_privacy() {
    let mut g = group_fixture();
    g["action"] = json!("Pergunto aos dois: Quem assinou? Penso em OCULTO.");
    g["journal"]["objective"] = json!("CADERNO");
    g["turns"] = json!([{"target":1,"text":"PRIVADO_B"}]);
    g["present"] = json!(0);
    let accepted = json!({"at":0,"phase":"ready","turns":[{},{"kind":"look","text":"Chove no cais. Só você nota o sinal."}]});
    let make = |action: &str, scene: &str| {
        group::plan(
            &g,
            &accepted,
            &json!({"speakers":[0,1],"publicAction":action,"publicScene":scene}),
            4,
        )
    };
    for bad in [
        "OCULTO",
        "Penso em OCULTO.",
        "Quem assinou? Penso em OCULTO.",
        "invenção",
    ] {
        assert!(make(bad, "").is_none());
    }
    assert!(make("", "Só você nota o sinal.").is_none());
    let mut plan = make("Quem assinou?", "Chove no cais.").unwrap();
    let prompt = group::agent_prompt(&g["book"][4]["cast"][0], &json!([]), &plan.context);
    assert!(prompt.contains("SEGREDO_A") && prompt.contains("Quem assinou?"));
    for bad in [
        "SEGREDO_B",
        "PLANO_A",
        "OCULTO",
        "CADERNO",
        "PRIVADO_B",
        "sinal",
    ] {
        assert!(!prompt.contains(bad));
    }
    for bad in [
        json!({"text":"Oi","gold":1}),
        json!({"text":"Lia: oi"}),
        json!({"text":"PLANO_A"}),
        json!({"text":"Você ganha 10 moedas."}),
        json!({"text":"x".repeat(1501)}),
    ] {
        assert!(plan.push(&g, bad).is_err());
    }
    plan.push(&g, json!({"text":"Conheço a letra."})).unwrap();
    let closing = group::closing_prompt(&plan.context);
    assert!(closing.contains("Conheço a letra.") && !closing.contains("SEGREDO_A"));
}

#[tokio::test]
#[ignore]
async fn group_privacy_local_recall() {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(&std::env::var("TEST_DATABASE_URL").unwrap())
        .await
        .unwrap();
    query("create temporary table memories (id serial,c uuid,mock bool,serial bigint,audience int,turn int,author text,reason text,place text,body text,document tsvector generated always as (to_tsvector('portuguese'::regconfig,body)) stored)").execute(&pool).await.unwrap();
    let game = scene::Game {
        g: group_fixture(),
        c: Id::new_v4(),
        seq: 1,
        mock: false,
        config: Value::Null,
        sheet: Value::Null,
    };
    for (id, place, body) in [
        (0, "Farol", "LEMBRANCA_A"),
        (1, "Farol", "LEMBRANCA_B"),
        (0, "Praça", "DISTANTE"),
        (-1, "Farol", "CADERNO"),
    ] {
        query("insert into memories(c,mock,serial,audience,turn,author,reason,place,body) values($1,false,1,$2,1,'Lia','Autoria',$3,$4)").bind(game.c).bind(id).bind(place).bind(body).execute(&pool).await.unwrap();
    }
    let mut next = game.g.clone();
    let mut plan=group::accept_initial(&mut next,json!({"kind":"look","text":"Chove no cais.","group":{"speakers":[0,1],"publicScene":"Chove no cais."}}),&game.sheet,&pace::select(&game.g,&game.config,2048),4).unwrap().unwrap();
    let (a, _) = plan.prompt(&pool, &game).await.unwrap();
    assert!(
        a.contains("LEMBRANCA_A")
            && !a.contains("LEMBRANCA_B")
            && !a.contains("DISTANTE")
            && !a.contains("CADERNO")
    );
    plan.push(&game.g, json!({"text":"A ponte caiu."})).unwrap();
    let (b, _) = plan.prompt(&pool, &game).await.unwrap();
    assert!(
        b.contains("LEMBRANCA_B")
            && b.contains("A ponte caiu.")
            && !b.contains("LEMBRANCA_A")
            && !b.contains("SEGREDO_A")
    );
}

#[test]
fn group_privacy_copied_thought() {
    let mut g = group_fixture();
    g["action"] = json!("Penso em ESMERALDA.");
    g["present"] = json!(0);
    let accepted = json!({"at":0,"phase":"ready","turns":[{"kind":"look","text":"ESMERALDA brilha na sala."}]});
    assert!(
        group::plan(
            &g,
            &accepted,
            &json!({"speakers":[0],"publicScene":"ESMERALDA brilha na sala."}),
            4
        )
        .is_none()
    );
}

#[test]
fn group_privacy_short_names_and_direct_questions() {
    let mut g = group_fixture();
    g["present"] = json!(0);
    let accepted = json!({"at":0,"phase":"ready","turns":[{"kind":"look","text":"Rui chegou."}]});
    for (question, tail) in [
        ("Quem veio?", " Penso em Rui."),
        ("Vocês sabem quem veio?", ""),
    ] {
        g["action"] = json!(format!("Pergunto aos dois: {question}{tail}"));
        let p = group::plan(
            &g,
            &accepted,
            &json!({"speakers":[0],"publicAction":question,"publicScene":"Rui chegou."}),
            4,
        )
        .unwrap();
        assert_eq!(p.context.public_action.as_deref(), Some(question));
        assert_eq!(p.context.public_scene.is_none(), !tail.is_empty());
    }
}

#[test]
fn group_privacy_rejects_private_copies() {
    let mut g = group_fixture();
    g["present"] = json!(0);
    g["action"] = json!("Observo o cais.");
    g["turns"] = json!([{"target":0,"action":"Bilhete azul.","text":"Código do portão."},{"speaker":"Lia","text":"Mensagem antiga."}]);
    let make = |text: &str| {
        let accepted = json!({"at":0,"phase":"ready","turns":[{},{},{"kind":"look","text":text}]});
        group::plan(
            &g,
            &accepted,
            &json!({"speakers":[0,1,"gm"],"publicScene":text}),
            4,
        )
    };
    let mut plan = make("Chove no cais.").unwrap();
    for private in [
        "SEGREDO_A",
        "SEGREDO_B",
        "PLANO_B",
        "O bilhete azul sumiu.",
        "Código do portão!",
        "Mensagem antiga.",
    ] {
        assert!(plan.push(&g, json!({"text":private})).is_err(), "{private}");
        assert!(make(private).is_none(), "{private}");
    }
    assert!(plan.context.messages.is_empty());
}

#[tokio::test]
#[ignore]
async fn group_witnesses() {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(&std::env::var("TEST_DATABASE_URL").unwrap())
        .await
        .unwrap();
    query("create temporary table memories(c uuid,mock bool,serial bigint,audience int,turn int,slot text,author text,reason text,place text,body text,unique(c,mock,serial,audience,turn,slot))").execute(&pool).await.unwrap();
    let mut game = scene::Game {
        g: group_fixture(),
        c: Id::new_v4(),
        seq: 1,
        mock: false,
        config: Value::Null,
        sheet: Value::Null,
    };
    let mut result = group::GroupResult {
        audience: vec![0, 1, 2],
        public_action: Some("Quem veio?".into()),
        messages: vec![],
        generation_count: 2,
        stop_reason: Some("invalid".into()),
    };
    let mut failed = json!({"action":"Quem veio? Penso em Tom.","text":"Chove.","place":"Farol"});
    group::attach(&mut failed, &result);
    assert!(failed.get("audience").is_none() && failed.get("publicAction").is_none());
    assert_eq!(failed["stopReason"], "invalid");
    result.messages = vec![
        json!({"role":"npc","speakerId":0,"name":"Lia","text":"Ana."}),
        json!({"role":"npc","speakerId":1,"name":"Lia","text":"Tom."}),
    ];
    result.generation_count = 3;
    result.stop_reason = None;
    let mut turn = json!({"action":"Quem veio? Penso em Tom.","text":"Chove.","place":"Farol"});
    group::attach(&mut turn, &result);
    assert_eq!(turn["text"], "Chove.");
    assert_eq!(turn["generationCount"], 3);
    assert_eq!(turn["messages"], json!(result.messages));
    game.g["turns"] = json!([failed, turn]);
    let mut tx = pool.begin().await.unwrap();
    game.index(&mut tx).await.unwrap();
    game.index(&mut tx).await.unwrap();
    let rows: Vec<(i32, i32, String, String)> =
        query_as("select audience,turn,reason,body from memories order by audience,turn,slot")
            .fetch_all(&mut *tx)
            .await
            .unwrap();
    assert_eq!(rows.len(), 15);
    assert!(rows.contains(&(
        -1,
        2,
        "Registro da mesa".into(),
        "Quem veio? Penso em Tom.".into()
    )));
    for id in 0..=2 {
        let heard: Vec<_> = rows
            .iter()
            .filter(|r| r.0 == id)
            .map(|r| (r.1, r.2.as_str(), r.3.as_str()))
            .collect();
        assert_eq!(
            heard,
            [
                (2, "Relato ouvido", "Quem veio?"),
                (2, if id == 0 { "Autoria" } else { "Relato ouvido" }, "Ana."),
                (2, if id == 1 { "Autoria" } else { "Relato ouvido" }, "Tom.")
            ]
        );
    }
    assert!(!rows.iter().any(|r| r.0 == 3));
    tx.commit().await.unwrap();

    // Replay the exact event payload format alongside a pre-group turn.
    let who = Id::new_v4();
    sqlx::raw_sql("create temporary table campaigns(id uuid,owner uuid,version bigint); create temporary table events(c uuid,seq bigint,kind text,payload jsonb,schema_version int default 1)").execute(&pool).await.unwrap();
    query("insert into campaigns values($1,$2,3)")
        .bind(game.c)
        .bind(who)
        .execute(&pool)
        .await
        .unwrap();
    let legacy = json!({"text":"Olá."});
    query("insert into events(c,seq,kind,payload) values($1,1,'configured',$2),($1,2,'scene',$3),($1,3,'scene',$4)").bind(game.c).bind(json!({"item":null,"config":{"participants":[]}})).bind(json!({"scene":legacy})).bind(json!({"scene":turn})).execute(&pool).await.unwrap();
    let mut h = HeaderMap::new();
    h.insert("x-session", who.to_string().parse().unwrap());
    let history = replay(State(pool), h, Path(game.c)).await.unwrap().0;
    assert_eq!(history["history"][0]["scene"], legacy);
    assert_eq!(history["history"][1]["scene"], turn);
}

#[test]
fn group_history() {
    let mut g = group_fixture();
    g["action"] = json!("Abro a carta");
    g["turns"]=json!((0..7).map(|i|json!({"place":"Farol","kind":"look","origin":"gm","action":i.to_string(),"text":if i==1{"A carta está aberta.".into()}else{"á".repeat(1500)},"messages":[{"role":"npc","speakerId":1,"name":"Lia","text":"é".repeat(1500)}]})).collect::<Vec<_>>());
    let p = turn::prompt(
        &g,
        &Value::Null,
        &Value::Null,
        &json!([{"turn":1,"text":"é".repeat(1500)}]),
    );
    let data: Value = serde_json::from_str(p.rsplit_once("Dados: ").unwrap().1).unwrap();
    let h = data["history"].as_array().unwrap();
    assert_eq!(h.len(), 6);
    assert_eq!(h[5]["messages"][0]["speakerId"], 1);
    assert_eq!(h[5]["messages"][0]["name"], "Lia");
    assert_eq!(p.matches("carta está aberta").count(), 1);
    assert_eq!(data["memory"], json!([]));
    let chars = data["earlierObservation"]
        .as_str()
        .unwrap_or_default()
        .chars()
        .count()
        + h.iter()
            .flat_map(|t| std::iter::once(t).chain(t["messages"].as_array().into_iter().flatten()))
            .map(|t| t["text"].as_str().unwrap().chars().count())
            .sum::<usize>();
    assert!(chars <= 9000);
}

async fn scene_db() -> (PgPool, PgPool, String) {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let db = PgPool::connect(&url).await.unwrap();
    let schema = format!("test_{}", Id::new_v4().simple());
    query(&format!("create schema {schema}"))
        .execute(&db)
        .await
        .unwrap();
    let opt = url
        .parse::<PgConnectOptions>()
        .unwrap()
        .options([("search_path", &schema)]);
    let p = PgPool::connect_with(opt).await.unwrap();
    sqlx::raw_sql(include_str!("../../schema.sql"))
        .execute(&p)
        .await
        .unwrap();
    (db, p, schema)
}
async fn scene_campaign(p: &PgPool, book: Value) -> (Id, Id) {
    let who = Id::new_v4();
    let c = Id::new_v4();
    let actor = Id::new_v4();
    query("insert into campaigns(id,owner,config) values($1,$2,$3)")
        .bind(c)
        .bind(who)
        .bind(json!({"participants":[],"audience":"adulto"}))
        .execute(p)
        .await
        .unwrap();
    query("insert into actors(c,id) values($1,$2)")
        .bind(c)
        .bind(actor)
        .execute(p)
        .await
        .unwrap();
    query("insert into sheets values($1,$2,$3)")
        .bind(c)
        .bind(actor)
        .bind(json!({"name":"Lua","skills":["Equilíbrio"],"role":"Guia","gold":99,"level":1,"hp":10,"max":10,"conditions":[],"system":"D20","stats":[10,10,10,10,10,10]}))
        .execute(p)
        .await
        .unwrap();
    query("insert into events(c,seq,kind,payload) select id,1,'configured',jsonb_build_object('config',config,'item',null) from campaigns where id=$1").bind(c).execute(p).await.unwrap();
    query("insert into dossiers(c,mock,version,input,destination,revision,model,state,parts,batch,lease,expires) values($1,false,1,'{}','',gen_random_uuid(),'mestre','ready',$2,gen_random_uuid(),gen_random_uuid(),now())").bind(c).bind(book).execute(p).await.unwrap();
    (who, c)
}
use tokio::sync::{mpsc, oneshot};
type Call = (Value, oneshot::Sender<Value>);
struct GroupApi {
    url: String,
    session: String,
    c: Id,
}
impl GroupApi {
    async fn new(p: &PgPool, cfg: Provider) -> Self {
        Self::with_routes(p, scene::routes().layer(Extension(cfg))).await
    }
    async fn with_routes(p: &PgPool, routes: Router<PgPool>) -> Self {
        let (who, c) = scene_campaign(p, group_fixture()["book"].clone()).await;
        let api = serve(routes.with_state(p.clone())).await;
        Self {
            url: format!("{api}/api/campaigns/{c}/scene"),
            session: who.to_string(),
            c,
        }
    }
    async fn state(&self, cmd: Option<&Value>) -> Value {
        let client = reqwest::Client::new();
        let req = match cmd {
            Some(a) => client.post(&self.url).json(a),
            None => client.get(&self.url),
        };
        req.header("x-session", &self.session)
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap()
    }
    async fn start(&self, limit: u8, talk: bool) -> Value {
        let s = self.state(None).await;
        let mut cmd = json!({"id":Id::new_v4(),"revision":s["revision"],"version":s["version"],"seq":s["seq"],"kind":"open","confirmed":true,"text":"","groupLimit":limit});
        if talk {
            cmd["kind"] = json!("talk");
            cmd["target"] = json!(0);
            cmd["text"] = json!("A senha é ESMERALDA");
        } else if s["phase"] == "ready" {
            cmd["kind"] = json!("act");
            cmd["text"] = json!("Observar a ponte");
        }
        assert_eq!(self.state(Some(&cmd)).await["phase"], "running");
        cmd
    }
    async fn done(&self) -> Value {
        for _ in 0..200 {
            let s = self.state(None).await;
            if s["phase"] != "running" {
                assert_eq!(s["phase"], "ready", "{s}");
                return s;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("still running")
    }
}
async fn scene_server() -> (Config, mpsc::Receiver<Call>) {
    let (tx, rx) = mpsc::channel(8);
    let base = serve(Router::new().route(
        "/chat/completions",
        post(move |Json(body): Json<Value>| {
            let tx = tx.clone();
            async move {
                let (reply, wait) = oneshot::channel();
                tx.send((body, reply)).await.unwrap();
                Json(wait.await.unwrap_or_default())
            }
        }),
    ))
    .await;
    (provider::fixture(&base), rx)
}
async fn next_call(rx: &mut mpsc::Receiver<Call>, model: &str) -> Call {
    let (body, reply) = tokio::time::timeout(Duration::from_secs(2), rx.recv())
        .await
        .expect("missing generation")
        .unwrap();
    assert_eq!(body["model"], model);
    (body, reply)
}
fn narration(last: Value) -> Value {
    json!({"kind":"look","text":"Uma luz ilumina a ponte. O vento sopra.","group":{"speakers":[0,1,last],"publicScene":"Uma luz ilumina a ponte."}})
}
fn answer(raw: Value) -> Value {
    json!({"choices":[{"message":{"content":raw.to_string()}}],"usage":{"prompt_tokens":2,"completion_tokens":3}})
}
#[tokio::test]
#[ignore = "requires disposable TEST_DATABASE_URL"]
async fn group_sequence() {
    let (db, p, schema) = scene_db().await;
    let (cfg, mut rx) = scene_server().await;
    let cfg = Arc::new(cfg);
    for (mode, limit, count) in [
        ("normal", 2, 2),
        ("normal", 1, 1),
        ("normal", 3, 3),
        ("normal", 4, 4),
        ("close", 4, 4),
        ("invalid", 4, 2),
        ("truncated", 4, 3),
        ("timeout", 4, 3),
        ("absent", 4, 1),
        ("single", 4, 1),
    ] {
        let api = GroupApi::new(&p, cfg.clone()).await;
        let cmd = api.start(limit, false).await;
        let raw = match mode {
            "single" => json!({"kind":"look","text":"Há luz na praia."}),
            "absent" => narration(json!(3)),
            "close" => narration(json!("gm")),
            _ => narration(json!(0)),
        };
        next_call(&mut rx, "mestre")
            .await
            .1
            .send(answer(raw))
            .unwrap();
        for i in 1..count {
            let closing = mode == "close" && i == 3;
            let (body, reply) = next_call(&mut rx, if closing { "mestre" } else { "ator" }).await;
            assert_eq!(body["max_tokens"], 496);
            let prompt = body.to_string();
            assert!(!prompt.contains("vento sopra"));
            assert_eq!(prompt.contains("SEGREDO_A"), !closing && i != 2);
            assert_eq!(prompt.contains("SEGREDO_B"), i == 2);
            assert_eq!(prompt.contains("Tenha cuidado"), i > 1);
            let mut res = answer(
                json!({"text":(["","Tenha cuidado com as pedras.","Conheço outro caminho.","Vamos então."][i])}),
            );
            if mode == "invalid" {
                res = answer(json!({"text":"Recebe ouro.","gold":10}));
            }
            if i == 2 && mode == "truncated" {
                res["choices"][0]["finish_reason"] = json!("length");
            }
            if i == 2 && mode == "timeout" {
                tokio::time::sleep(Duration::from_millis(1100)).await;
            }
            let _ = reply.send(res);
        }
        let s = api.done().await;
        let turn = &s["turns"][0];
        assert_eq!(turn["generationCount"], count);
        let failed = matches!(mode, "invalid" | "truncated" | "timeout");
        if failed {
            assert_eq!(turn["stopReason"], mode);
        }
        if mode == "invalid" {
            assert!(turn["audience"].is_null());
        }
        if mode == "close" {
            assert_eq!(turn["messages"][2]["role"], "gm");
        }
        assert_eq!(
            turn["messages"].as_array().map_or(0, Vec::len),
            count - 1 - usize::from(failed)
        );
        assert_eq!(api.state(Some(&cmd)).await, s);
        assert_eq!(s["usage"]["partial"], mode == "timeout");
        assert_eq!(
            s["usage"]["tokens"],
            5 * (count - usize::from(mode == "timeout"))
        );
        let mut headers = HeaderMap::new();
        headers.insert("x-session", api.session.parse().unwrap());
        let history = replay(State(p.clone()), headers, Path(api.c))
            .await
            .unwrap()
            .0;
        let mut expected = turn.clone();
        expected.as_object_mut().unwrap().remove("recoverable");
        assert_eq!(history["history"][0]["scene"], expected);
        if mode == "single" {
            api.start(4, true).await;
            next_call(&mut rx, "ator")
                .await
                .1
                .send(answer(json!({"kind":"talk","text":"Olá, viajante."})))
                .unwrap();
            assert_eq!(api.done().await["turns"][1]["generationCount"], 1);
            api.start(4, false).await;
            next_call(&mut rx, "mestre")
                .await
                .1
                .send(answer(narration(json!(0))))
                .unwrap();
            next_call(&mut rx, "ator")
                .await
                .1
                .send(answer(json!({"text":"Use ESMERALDA no portão."})))
                .unwrap();
            let state = api.done().await;
            let rejected = &state["turns"][2];
            assert_eq!(rejected["generationCount"], 2);
            assert_eq!(rejected["stopReason"], "invalid");
            assert!(rejected["messages"].is_null() && rejected["audience"].is_null());
            let leaked:i64=query_scalar("select count(*) from memories where c=$1 and audience in (1,2) and body ilike '%esmeralda%'").bind(api.c).fetch_one(&p).await.unwrap();
            assert_eq!(leaked, 0);
        }
        assert!(rx.is_empty());
    }
    p.close().await;
    query(&format!("drop schema {schema} cascade"))
        .execute(&db)
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "requires disposable TEST_DATABASE_URL"]
async fn group_recovery() {
    let (db, p, schema) = scene_db().await;
    for mode in ["expired", "revision", "reset", "delete"] {
        let (cfg, mut rx) = scene_server().await;
        let cfg = Arc::new(cfg);
        // The router only borrows the provider. Once the test releases it,
        // the late worker is its last owner until resolve has returned.
        let worker = Arc::downgrade(&cfg);
        let provider = worker.clone();
        let routes = scene::routes().layer(axum::middleware::from_fn(
            move |mut req: axum::extract::Request, next: axum::middleware::Next| {
                req.extensions_mut().insert(provider.upgrade().unwrap());
                next.run(req)
            },
        ));
        let api = GroupApi::with_routes(&p, routes).await;
        let assets = || {
            query_scalar::<_,Value>("select jsonb_build_array(body,(select count(*) from items where c=$1)) from sheets where c=$1").bind(api.c).fetch_one(&p)
        };
        let before = assets().await.unwrap();
        api.start(4, false).await;
        next_call(&mut rx, "mestre")
            .await
            .1
            .send(answer(narration(json!(0))))
            .unwrap();
        next_call(&mut rx, "ator")
            .await
            .1
            .send(answer(json!({"text":"Tenha cuidado."})))
            .unwrap();
        let late = next_call(&mut rx, "ator").await.1;
        let pending = api.state(None).await;
        assert!(!pending.to_string().contains("Tenha cuidado"));
        assert_eq!(pending["turns"], json!([]));
        assert_eq!(
            query_scalar::<_, i64>("select count(*) from memories where c=$1")
                .bind(api.c)
                .fetch_one(&p)
                .await
                .unwrap(),
            0
        );
        let sql = match mode {
            "expired" => "update scenes set expires=now() where c=$1",
            "revision" => "update scenes set revision=gen_random_uuid() where c=$1",
            "reset" => "delete from scenes where c=$1",
            _ => "delete from campaigns where id=$1",
        };
        query(sql).bind(api.c).execute(&p).await.unwrap();
        if mode == "expired" {
            let (a, b) = tokio::join!(api.state(None), api.state(None));
            assert_eq!(a, b);
            assert_eq!(a["turns"][0]["messages"][0]["text"], "Tenha cuidado.");
            assert_eq!(a["turns"][0]["stopReason"], "interrupted");
            assert_eq!(a["turns"][0]["generationCount"], 3);
            assert_eq!(a["journal"]["gold"], 99);
            assert_eq!(assets().await.unwrap(), before);
            // Opening initializes the hidden clock at segment one.
            let clock: Value = query_scalar("select game->'clock' from scenes where c=$1")
                .bind(api.c)
                .fetch_one(&p)
                .await
                .unwrap();
            assert_eq!(clock, 1);
        } else if mode == "revision" {
            assert_eq!(api.state(None).await["phase"], "paused");
        }
        drop(cfg);
        assert!(worker.strong_count() > 0);
        late.send(answer(json!({"text":"Cheguei tarde."}))).unwrap();
        tokio::time::timeout(Duration::from_secs(2), async {
            while worker.strong_count() > 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("late worker still active");
        if mode != "delete" {
            let charged: i64 = query_scalar(
                "select count(*) from scene_usage where c=$1 and input=2 and output=3",
            )
            .bind(api.c)
            .fetch_one(&p)
            .await
            .unwrap();
            assert_eq!(charged, 3);
        }
        assert!(rx.is_empty());
        let published_events: i64 =
            query_scalar("select count(*) from events where kind='scene' and c=$1")
                .bind(api.c)
                .fetch_one(&p)
                .await
                .unwrap();
        if mode == "expired" {
            assert_eq!(published_events, 1);
        } else {
            assert_eq!(published_events, 0);
        }
    }
    p.close().await;
    query(&format!("drop schema {schema} cascade"))
        .execute(&db)
        .await
        .unwrap();
}
#[tokio::test]
#[ignore = "requires disposable TEST_DATABASE_URL"]
async fn group_quota() {
    let (db, p, schema) = scene_db().await;
    let (mut cfg, mut rx) = scene_server().await;
    cfg.scene_budget = 3;
    let cfg = Arc::new(cfg);
    let a = GroupApi::new(&p, cfg.clone()).await;
    let b = GroupApi::new(&p, cfg).await;
    tokio::join!(a.start(4, false), b.start(4, false));
    // Both initial calls have consumed their slots before either agent can run.
    let first = next_call(&mut rx, "mestre").await.1;
    let second = next_call(&mut rx, "mestre").await.1;
    for reply in [first, second] {
        reply.send(answer(narration(json!(0)))).unwrap();
    }
    next_call(&mut rx, "ator")
        .await
        .1
        .send(answer(json!({"text":"Tenha cuidado."})))
        .unwrap();
    let (a, b) = tokio::join!(a.done(), b.done());
    assert_eq!(a["remaining"], 0);
    let turns = [&a["turns"][0], &b["turns"][0]];
    assert_eq!(
        turns
            .iter()
            .map(|t| t["generationCount"].as_u64().unwrap())
            .sum::<u64>(),
        3
    );
    assert!(turns.iter().any(|t| t["stopReason"] == "quota"));
    assert!(rx.is_empty());
    p.close().await;
    query(&format!("drop schema {schema} cascade"))
        .execute(&db)
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "requires disposable TEST_DATABASE_URL"]
async fn group_quota_clip() {
    let (db, p, schema) = scene_db().await;
    let (mut cfg, mut rx) = scene_server().await;
    cfg.scene_budget = 4;
    let cfg = Arc::new(cfg);
    // The first player authorizes two. The second authorizes four with only two remaining.
    for (limit, reason) in [(2, Value::Null), (4, json!("quota"))] {
        let api = GroupApi::new(&p, cfg.clone()).await;
        api.start(limit, false).await;
        next_call(&mut rx, "mestre")
            .await
            .1
            .send(answer(narration(json!(0))))
            .unwrap();
        next_call(&mut rx, "ator")
            .await
            .1
            .send(answer(json!({"text":"Tenha cuidado."})))
            .unwrap();
        let s = api.done().await;
        assert_eq!(s["turns"][0]["generationCount"], 2);
        assert_eq!(s["turns"][0]["stopReason"], reason);
        assert!(rx.is_empty());
    }
    p.close().await;
    query(&format!("drop schema {schema} cascade"))
        .execute(&db)
        .await
        .unwrap();
}
