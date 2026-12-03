use axum::body::Body;
use axum::http::{Request, StatusCode};
use content_planner_server::store::{
    hash_password, session_key, Account, Store, DEFAULT_WORKSPACE_ID,
};
use content_planner_server::{app, new_state};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn body_json(res: axum::response::Response) -> Value {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

async fn send_ws(
    app: axum::Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    workspace: Option<&str>,
    body: Value,
) -> axum::response::Response {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    if let Some(workspace) = workspace {
        builder = builder.header("x-workspace-id", workspace);
    }
    app.oneshot(builder.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap()
}

async fn create_link(
    app: axum::Router,
    content_id: &str,
    token: Option<&str>,
    workspace: Option<&str>,
    body: Value,
) -> Value {
    let res = send_ws(
        app,
        "POST",
        &format!("/api/content/{content_id}/review-links"),
        token,
        workspace,
        body,
    )
    .await;
    let status = res.status();
    let body = body_json(res).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

async fn public_get(app: axum::Router, token: &str) -> axum::response::Response {
    app.oneshot(
        Request::builder()
            .method("GET")
            .uri("/api/public/reviews")
            .header("x-review-token", token)
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .unwrap()
}

async fn public_post(
    app: axum::Router,
    path: &str,
    token: &str,
    body: Value,
) -> axum::response::Response {
    app.oneshot(
        Request::builder()
            .method("POST")
            .uri(path)
            .header("content-type", "application/json")
            .header("x-review-token", token)
            .body(Body::from(body.to_string()))
            .unwrap(),
    )
    .await
    .unwrap()
}

async fn login(app: axum::Router, email: &str, password: &str) -> String {
    let res = send_ws(
        app,
        "POST",
        "/api/auth/login",
        None,
        None,
        json!({ "email": email, "password": password }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    body_json(res).await["token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn review_links_create_list_and_revoke() {
    let state = new_state();
    let app = app(state.clone());

    let created = create_link(
        app.clone(),
        "c-welcome",
        None,
        None,
        json!({ "allowDownload": true }),
    )
    .await;
    let id = created["id"].as_str().unwrap().to_string();
    let token = created["token"].as_str().unwrap().to_string();
    assert_eq!(token.len(), 64);
    assert!(token.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(created["allowDownload"], true);
    assert!(created["url"]
        .as_str()
        .unwrap()
        .ends_with(&format!("/#/review/{token}")));
    let created_at =
        chrono::DateTime::parse_from_rfc3339(created["createdAt"].as_str().unwrap()).unwrap();
    let expires_at =
        chrono::DateTime::parse_from_rfc3339(created["expiresAt"].as_str().unwrap()).unwrap();
    assert!(expires_at > created_at);

    {
        let store = state.read().await;
        let link = store.reviews.iter().find(|link| link.id == id).unwrap();
        assert_eq!(link.content_id, "c-welcome");
        assert_eq!(link.workspace_id, DEFAULT_WORKSPACE_ID);
        assert_eq!(link.token_hash, session_key(&token));
        assert_ne!(link.token_hash, token);
        assert!(!link.created_by.trim().is_empty());
        assert!(!link.revoked);
        assert!(link.allow_download);
    }

    let res = send_ws(
        app.clone(),
        "GET",
        "/api/content/c-welcome/review-links",
        None,
        None,
        json!({}),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let listed = body_json(res).await;
    let rows = listed.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], id);
    assert_eq!(rows[0]["revoked"], false);
    assert_eq!(rows[0]["commentCount"], 0);
    assert_eq!(rows[0]["allowDownload"], true);
    assert!(rows[0]["decision"].is_null());
    assert!(
        rows[0].get("token").is_none(),
        "the listing must never expose the raw token"
    );

    let res = send_ws(
        app.clone(),
        "DELETE",
        &format!("/api/review-links/{id}"),
        None,
        None,
        json!({}),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(body_json(res).await["ok"], true);

    let listed = body_json(
        send_ws(
            app,
            "GET",
            "/api/content/c-welcome/review-links",
            None,
            None,
            json!({}),
        )
        .await,
    )
    .await;
    assert_eq!(listed[0]["revoked"], true);
}

#[tokio::test]
async fn public_review_allows_comments_and_records_a_decision() {
    let state = new_state();
    let app = app(state.clone());
    let created = create_link(
        app.clone(),
        "c-welcome",
        None,
        None,
        json!({ "allowDownload": true }),
    )
    .await;
    let token = created["token"].as_str().unwrap().to_string();

    let res = public_get(app.clone(), &token).await;
    assert_eq!(res.status(), StatusCode::OK);
    let review = body_json(res).await;
    assert_eq!(review["content"]["id"], "c-welcome");
    assert_eq!(
        review["content"]["title"],
        "Why slow mornings changed our year"
    );
    assert!(review["content"]["body"]
        .as_str()
        .unwrap()
        .contains("slow mornings"));
    assert!(!review["workspaceName"].as_str().unwrap().is_empty());
    assert_eq!(review["allowDownload"], true);
    assert!(review["decision"].is_null());
    assert_eq!(review["decisionNote"], "");
    assert!(review["decidedAt"].is_null());
    assert_eq!(review["comments"].as_array().unwrap().len(), 0);

    let res = public_post(
        app.clone(),
        "/api/public/reviews/comments",
        &token,
        json!({ "authorName": "คุณลูกค้า", "body": "ตรงนี้ขอแก้ headline หน่อย" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let comment = body_json(res).await;
    assert_eq!(comment["comment"]["authorName"], "คุณลูกค้า");
    assert_eq!(comment["comment"]["body"], "ตรงนี้ขอแก้ headline หน่อย");
    assert!(comment["comment"]["id"]
        .as_str()
        .unwrap()
        .starts_with("rc-"));

    let res = public_post(
        app.clone(),
        "/api/public/reviews/decision",
        &token,
        json!({ "decision": "approved", "note": "อนุมัติแล้ว" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let decided = body_json(res).await;
    assert_eq!(decided["decision"], "approved");
    assert_eq!(decided["decisionNote"], "อนุมัติแล้ว");
    assert!(decided["decidedAt"].is_string());

    let review = body_json(public_get(app.clone(), &token).await).await;
    assert_eq!(review["decision"], "approved");
    assert_eq!(review["decisionNote"], "อนุมัติแล้ว");
    assert!(review["decidedAt"].is_string());
    let comments = review["comments"].as_array().unwrap();
    assert_eq!(comments.len(), 1);
    assert_eq!(comments[0]["authorName"], "คุณลูกค้า");

    let listed = body_json(
        send_ws(
            app,
            "GET",
            "/api/content/c-welcome/review-links",
            None,
            None,
            json!({}),
        )
        .await,
    )
    .await;
    assert_eq!(listed[0]["commentCount"], 1);
    assert_eq!(listed[0]["decision"], "approved");
}

#[tokio::test]
async fn unknown_revoked_and_expired_reviews_are_not_found() {
    let state = new_state();
    let app = app(state.clone());

    let unknown = public_get(app.clone(), "deadbeef").await;
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    assert_eq!(body_json(unknown).await["error"], "review not found");

    let revoked = create_link(app.clone(), "c-welcome", None, None, json!({})).await;
    let revoked_token = revoked["token"].as_str().unwrap().to_string();
    let revoked_id = revoked["id"].as_str().unwrap().to_string();
    let res = send_ws(
        app.clone(),
        "DELETE",
        &format!("/api/review-links/{revoked_id}"),
        None,
        None,
        json!({}),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);

    assert_eq!(
        public_get(app.clone(), &revoked_token).await.status(),
        StatusCode::NOT_FOUND
    );
    let comment = public_post(
        app.clone(),
        "/api/public/reviews/comments",
        &revoked_token,
        json!({ "authorName": "A", "body": "B" }),
    )
    .await;
    assert_eq!(comment.status(), StatusCode::NOT_FOUND);
    let decision = public_post(
        app.clone(),
        "/api/public/reviews/decision",
        &revoked_token,
        json!({ "decision": "approved" }),
    )
    .await;
    assert_eq!(decision.status(), StatusCode::NOT_FOUND);

    let expired = create_link(app.clone(), "c-bts", None, None, json!({})).await;
    let expired_token = expired["token"].as_str().unwrap().to_string();
    let expired_id = expired["id"].as_str().unwrap().to_string();
    {
        let mut store = state.write().await;
        let link = store
            .reviews
            .iter_mut()
            .find(|link| link.id == expired_id)
            .unwrap();
        link.expires_at = (chrono::Utc::now() - chrono::Duration::hours(1))
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    }

    assert_eq!(
        public_get(app.clone(), &expired_token).await.status(),
        StatusCode::NOT_FOUND
    );
    let comment = public_post(
        app.clone(),
        "/api/public/reviews/comments",
        &expired_token,
        json!({ "authorName": "A", "body": "B" }),
    )
    .await;
    assert_eq!(comment.status(), StatusCode::NOT_FOUND);
    let decision = public_post(
        app,
        "/api/public/reviews/decision",
        &expired_token,
        json!({ "decision": "changes_requested" }),
    )
    .await;
    assert_eq!(decision.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn review_links_are_isolated_per_workspace() {
    let state = new_state();
    let app = app(state.clone());

    let workspace = body_json(
        send_ws(
            app.clone(),
            "POST",
            "/api/workspaces",
            None,
            None,
            json!({ "name": "Other Studio" }),
        )
        .await,
    )
    .await;
    let ws = workspace["id"].as_str().unwrap().to_string();

    // Content from the default workspace cannot be shared into another one.
    let res = send_ws(
        app.clone(),
        "POST",
        "/api/content/c-welcome/review-links",
        None,
        Some(&ws),
        json!({}),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    let res = send_ws(
        app.clone(),
        "GET",
        "/api/content/c-welcome/review-links",
        None,
        Some(&ws),
        json!({}),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    let content = body_json(
        send_ws(
            app.clone(),
            "POST",
            "/api/content",
            None,
            Some(&ws),
            json!({
                "title": "Other workspace draft",
                "kind": "article",
                "status": "draft",
                "body": "Only workspace B may see this.",
                "excerpt": "B only",
            }),
        )
        .await,
    )
    .await;
    let content_id = content["id"].as_str().unwrap().to_string();
    let created = create_link(
        app.clone(),
        &content_id,
        None,
        Some(&ws),
        json!({ "expiresHours": 24 }),
    )
    .await;
    let link_id = created["id"].as_str().unwrap().to_string();
    let token = created["token"].as_str().unwrap().to_string();

    // Another workspace cannot list, create for, or revoke the link.
    let res = send_ws(
        app.clone(),
        "GET",
        &format!("/api/content/{content_id}/review-links"),
        None,
        None,
        json!({}),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    let res = send_ws(
        app.clone(),
        "POST",
        &format!("/api/content/{content_id}/review-links"),
        None,
        None,
        json!({}),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    let res = send_ws(
        app.clone(),
        "DELETE",
        &format!("/api/review-links/{link_id}"),
        None,
        None,
        json!({}),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    {
        let store = state.read().await;
        let link = store
            .reviews
            .iter()
            .find(|link| link.id == link_id)
            .unwrap();
        assert!(!link.revoked, "cross-workspace revoke must not apply");
    }

    // The public link still resolves by token, with its own workspace name.
    let review = body_json(public_get(app, &token).await).await;
    assert_eq!(review["content"]["id"], content_id);
    assert_eq!(review["workspaceName"], "Other Studio");
}

#[tokio::test]
async fn review_links_require_content_publish_permission() {
    let state = new_state();
    {
        let mut store = state.write().await;
        store.setup.auth_required = true;
        store.setup.users.push(content_planner_server::model::User {
            name: "Viewer Vic".into(),
            role: "Viewer".into(),
            username: Some("viewer-studio.local".into()),
        });
        store.accounts.insert(
            "viewer@studio.local".into(),
            Account {
                name: "Viewer Vic".into(),
                username: "viewer-studio.local".into(),
                email: "viewer@studio.local".into(),
                password_hash: hash_password("viewerpass1234"),
                email_verified: true,
                plan: "free".into(),
                last_active: None,
            },
        );
        // The owner is the seeded demo account; Review Hub is an agency-tier
        // feature, so give this deployment-wide owner an eligible plan.
        if let Some(owner) = store.accounts.get_mut("owner@studio.local") {
            owner.plan = "agency".into();
        }
    }
    let app = app(state);

    let anonymous = send_ws(
        app.clone(),
        "POST",
        "/api/content/c-welcome/review-links",
        None,
        None,
        json!({}),
    )
    .await;
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

    let viewer = login(app.clone(), "viewer@studio.local", "viewerpass1234").await;
    let denied = send_ws(
        app.clone(),
        "POST",
        "/api/content/c-welcome/review-links",
        Some(&viewer),
        None,
        json!({}),
    )
    .await;
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    let denied_list = send_ws(
        app.clone(),
        "GET",
        "/api/content/c-welcome/review-links",
        Some(&viewer),
        None,
        json!({}),
    )
    .await;
    assert_eq!(denied_list.status(), StatusCode::FORBIDDEN);

    let owner = login(app.clone(), "owner@studio.local", "demo1234").await;
    let created = create_link(app, "c-welcome", Some(&owner), None, json!({})).await;
    assert!(created["token"].is_string());
}

#[tokio::test]
async fn deleting_content_removes_its_review_links() {
    let state = new_state();
    let app = app(state.clone());
    let created = create_link(app.clone(), "c-welcome", None, None, json!({})).await;
    let token = created["token"].as_str().unwrap().to_string();

    let deleted = send_ws(
        app.clone(),
        "DELETE",
        "/api/content/c-welcome",
        None,
        None,
        json!({}),
    )
    .await;
    assert_eq!(deleted.status(), StatusCode::OK);

    let gone = public_get(app, &token).await;
    assert_eq!(gone.status(), StatusCode::NOT_FOUND);
    assert!(state.read().await.reviews.is_empty());
}

#[tokio::test]
async fn review_hub_requires_an_agency_plan() {
    let state = new_state();
    {
        let mut store = state.write().await;
        store.setup.auth_required = true;
        if let Some(owner) = store.accounts.get_mut("owner@studio.local") {
            owner.plan = "free".into();
        }
    }
    let app = app(state.clone());

    let owner = login(app.clone(), "owner@studio.local", "demo1234").await;
    let denied = send_ws(
        app.clone(),
        "POST",
        "/api/content/c-welcome/review-links",
        Some(&owner),
        None,
        json!({}),
    )
    .await;
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);

    {
        let mut store = state.write().await;
        store.accounts.get_mut("owner@studio.local").unwrap().plan = "agency".into();
    }
    let created = create_link(app, "c-welcome", Some(&owner), None, json!({})).await;
    assert!(created["token"].is_string());
}

#[tokio::test]
async fn snapshots_store_only_review_token_hashes_and_cleanup_is_scoped() {
    let state = new_state();
    let app = app(state.clone());
    let created = create_link(app, "c-welcome", None, None, json!({})).await;
    let token = created["token"].as_str().unwrap().to_string();
    let hash = session_key(&token);

    let bytes = state.read().await.snapshot_bytes().unwrap();
    let json = String::from_utf8(bytes.clone()).unwrap();
    assert!(
        !json.contains(&token),
        "the raw review token must never be persisted"
    );
    assert!(
        json.contains(&hash),
        "the token hash is what the snapshot keeps"
    );

    let mut reloaded = Store::from_snapshot_bytes(&bytes).unwrap();
    assert_eq!(reloaded.reviews.len(), 1);
    assert_eq!(reloaded.reviews[0].token_hash, hash);

    // Snapshots written before the field existed still load.
    let mut legacy: Value = serde_json::from_slice(&bytes).unwrap();
    legacy.as_object_mut().unwrap().remove("reviews");
    let legacy = Store::from_snapshot_bytes(&serde_json::to_vec(&legacy).unwrap()).unwrap();
    assert!(legacy.reviews.is_empty());
    assert!(Store::fresh().reviews.is_empty());

    let mut other = reloaded.reviews[0].clone();
    other.id = "rl-other".into();
    other.workspace_id = "ws-other".into();
    other.token_hash = session_key("another-token");
    reloaded.reviews.push(other);
    reloaded.clear_workspace_data(DEFAULT_WORKSPACE_ID);
    assert_eq!(reloaded.reviews.len(), 1);
    assert_eq!(reloaded.reviews[0].workspace_id, "ws-other");
    reloaded.clear_workspace_data("ws-other");
    assert!(reloaded.reviews.is_empty());
}

#[tokio::test]
async fn public_review_input_is_validated() {
    let app = app(new_state());
    let created = create_link(app.clone(), "c-welcome", None, None, json!({})).await;
    let token = created["token"].as_str().unwrap().to_string();

    let long_name = "x".repeat(81);
    let res = public_post(
        app.clone(),
        "/api/public/reviews/comments",
        &token,
        json!({ "authorName": long_name, "body": "hello" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let res = public_post(
        app.clone(),
        "/api/public/reviews/comments",
        &token,
        json!({ "authorName": "A", "body": "x".repeat(4001) }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let res = public_post(
        app.clone(),
        "/api/public/reviews/comments",
        &token,
        json!({ "authorName": "   ", "body": "hello" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    let res = public_post(
        app.clone(),
        "/api/public/reviews/decision",
        &token,
        json!({ "decision": "maybe" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let res = public_post(
        app.clone(),
        "/api/public/reviews/decision",
        &token,
        json!({ "decision": "approved", "note": "x".repeat(2001) }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    let too_long = send_ws(
        app,
        "POST",
        "/api/content/c-welcome/review-links",
        None,
        None,
        json!({ "expiresHours": 721 }),
    )
    .await;
    assert_eq!(too_long.status(), StatusCode::BAD_REQUEST);
}
