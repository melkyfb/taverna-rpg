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
