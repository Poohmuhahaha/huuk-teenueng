use axum::body::Body;
use axum::http::{Request, StatusCode};
use content_planner_server::billing::{self, PlanLimits};
use content_planner_server::model::User;
use content_planner_server::store::{hash_password, Account};
use content_planner_server::{app, new_state, AppState};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn body_json(res: axum::response::Response) -> serde_json::Value {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

async fn send_auth(
    app: axum::Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: serde_json::Value,
) -> axum::response::Response {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    app.oneshot(builder.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap()
}

/// Auth-on state with the seeded workspace assigned to a third party, so the
/// test accounts start with zero visible workspaces. Returns one session token
/// per account, in order.
async fn auth_state(accounts: &[(&str, &str)]) -> (AppState, Vec<String>) {
    let state = new_state();
    let tokens = {
        let mut store = state.write().await;
        store.setup.auth_required = true;
        store.demo_mode = false;
        store.workspaces[0].owner = "seed-owner@example.com".into();
        let hash = hash_password("longenough123");
        let mut tokens = Vec::with_capacity(accounts.len());
        for (email, plan) in accounts {
            store.accounts.insert(
                (*email).into(),
                Account {
                    name: format!("User {email}"),
                    username: email.replace('@', "-"),
                    email: (*email).into(),
                    password_hash: hash.clone(),
                    email_verified: true,
                    plan: (*plan).into(),
                    last_active: None,
                },
            );
            store.setup.users.push(User {
                name: format!("User {email}"),
                role: "Owner".into(),
                username: Some(email.replace('@', "-")),
            });
            tokens.push(store.open_session(email));
        }
        tokens
    };
    (state, tokens)
}

#[test]
fn plan_limits_match_the_published_offer() {
    assert_eq!(
        billing::limits("free"),
        PlanLimits {
            max_workspaces: 1,
            max_members: 0,
            review_hub: false,
            social_publish: false,
            analytics: false,
        }
    );
    let starter = billing::limits("starter");
    assert_eq!((starter.max_workspaces, starter.max_members), (1, 0));
    let growth = billing::limits("growth");
    assert_eq!((growth.max_workspaces, growth.max_members), (5, 5));
    let agency = billing::limits("agency");
    assert_eq!((agency.max_workspaces, agency.max_members), (20, 20));
    let enterprise = billing::limits("enterprise");
    assert_eq!(
        (enterprise.max_workspaces, enterprise.max_members),
        (50, 50)
    );
}

#[test]
fn legacy_plan_names_map_to_canonical_plans() {
    assert_eq!(billing::normalize("pro"), "growth");
    assert_eq!(billing::normalize("business"), "agency");
    assert_eq!(billing::normalize(" Business "), "agency");
    assert_eq!(billing::limits("pro"), billing::limits("growth"));
    assert_eq!(billing::limits("business"), billing::limits("agency"));
    assert_eq!(billing::limits("unknown"), billing::limits("free"));
}

#[test]
fn premium_features_are_gated_by_plan() {
    for plan in ["free", "starter", "growth"] {
        assert!(!billing::allows_review_hub(plan), "{plan}");
        assert!(!billing::allows_social_publish(plan), "{plan}");
    }
    for plan in ["agency", "business", "enterprise"] {
        assert!(billing::allows_review_hub(plan), "{plan}");
        assert!(billing::allows_social_publish(plan), "{plan}");
    }
    assert!(!billing::allows_analytics("starter"));
    assert!(billing::allows_analytics("growth"));
    assert!(billing::allows_analytics("agency"));
}

#[test]
fn deployment_caps_are_enforced_as_hard_ceilings() {
    assert_eq!(billing::limits("enterprise").workspace_cap(), 50);
    assert_eq!(
        billing::limits("enterprise").member_cap(),
        content_planner_server::store::MAX_ACCOUNTS
    );
    for plan in billing::PLAN_NAMES {
        let limits = billing::limits(plan);
        assert!(limits.workspace_cap() <= 50, "{plan}");
        assert!(
            limits.member_cap() <= content_planner_server::store::MAX_ACCOUNTS,
            "{plan}"
        );
    }
}

#[tokio::test]
async fn free_plan_creates_the_first_workspace_but_not_a_second() {
    let (state, tokens) = auth_state(&[("free@example.com", "free")]).await;
    let app = app(state);

    let first = send_auth(
        app.clone(),
        "POST",
        "/api/workspaces",
        Some(&tokens[0]),
        serde_json::json!({ "name": "First workspace" }),
    )
    .await;
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(body_json(first).await["isOwner"], true);

    let second = send_auth(
        app,
        "POST",
        "/api/workspaces",
        Some(&tokens[0]),
        serde_json::json!({ "name": "Second workspace" }),
    )
    .await;
    assert_eq!(second.status(), StatusCode::BAD_REQUEST);
    let error = body_json(second).await["error"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(error.contains("free plan"), "{error}");
    assert!(error.contains("1 workspace"), "{error}");
}

#[tokio::test]
async fn agency_alias_allows_multiple_workspaces() {
    let (state, tokens) = auth_state(&[("agency@example.com", "business")]).await;
    let app = app(state);

    for name in ["Client A", "Client B", "Client C"] {
        let created = send_auth(
            app.clone(),
            "POST",
            "/api/workspaces",
            Some(&tokens[0]),
            serde_json::json!({ "name": name }),
        )
        .await;
        assert_eq!(created.status(), StatusCode::OK, "{name}");
    }
}

#[tokio::test]
async fn demo_mode_keeps_only_the_deployment_ceiling() {
    let app = app(new_state());
    for name in ["Demo A", "Demo B"] {
        let created = send_auth(
            app.clone(),
            "POST",
            "/api/workspaces",
            None,
            serde_json::json!({ "name": name }),
        )
        .await;
        assert_eq!(created.status(), StatusCode::OK, "{name}");
    }
}

#[tokio::test]
async fn free_plan_cannot_add_workspace_members() {
    let (state, tokens) = auth_state(&[
        ("owner@example.com", "free"),
        ("member@example.com", "free"),
    ])
    .await;
    {
        let mut store = state.write().await;
        store.workspaces[0].owner = "owner@example.com".into();
    }
    let app = app(state);
    let members_uri = format!(
        "/api/workspaces/{}/members",
        content_planner_server::store::DEFAULT_WORKSPACE_ID
    );

    let added = send_auth(
        app.clone(),
        "POST",
        &members_uri,
        Some(&tokens[0]),
        serde_json::json!({ "email": "member@example.com" }),
    )
    .await;
    assert_eq!(added.status(), StatusCode::BAD_REQUEST);
    let error = body_json(added).await["error"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        error.contains("does not include workspace members"),
        "{error}"
    );

    let listed = body_json(
        send_auth(
            app,
            "GET",
            &members_uri,
            Some(&tokens[0]),
            serde_json::json!({}),
        )
        .await,
    )
    .await;
    assert!(listed["members"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn growth_plan_allows_five_members_then_rejects_the_sixth() {
    let (state, tokens) = auth_state(&[
        ("owner@example.com", "growth"),
        ("member1@example.com", "free"),
        ("member2@example.com", "free"),
        ("member3@example.com", "free"),
        ("member4@example.com", "free"),
        ("member5@example.com", "free"),
        ("member6@example.com", "free"),
    ])
    .await;
    {
        let mut store = state.write().await;
        store.workspaces[0].owner = "owner@example.com".into();
    }
    let app = app(state);
    let members_uri = format!(
        "/api/workspaces/{}/members",
        content_planner_server::store::DEFAULT_WORKSPACE_ID
    );

    for i in 1..=5 {
        let added = send_auth(
            app.clone(),
            "POST",
            &members_uri,
            Some(&tokens[0]),
            serde_json::json!({ "email": format!("member{i}@example.com") }),
        )
        .await;
        assert_eq!(added.status(), StatusCode::OK, "member {i}");
    }

    let sixth = send_auth(
        app.clone(),
        "POST",
        &members_uri,
        Some(&tokens[0]),
        serde_json::json!({ "email": "member6@example.com" }),
    )
    .await;
    assert_eq!(sixth.status(), StatusCode::BAD_REQUEST);
    let error = body_json(sixth).await["error"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(error.contains("growth plan"), "{error}");
    assert!(error.contains("5 workspace members"), "{error}");

    let listed = body_json(
        send_auth(
            app,
            "GET",
            &members_uri,
            Some(&tokens[0]),
            serde_json::json!({}),
        )
        .await,
    )
    .await;
    assert_eq!(listed["members"].as_array().unwrap().len(), 5);
}
