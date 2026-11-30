use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::{
    body::Body,
    extract::{Form, Path, State},
    http::{Request, StatusCode},
    routing::post,
    Json, Router,
};
use content_planner_server::social::{facebook_post_url, publish_facebook_page, MAX_MESSAGE_CHARS};
use content_planner_server::{app, new_state};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

type Seen = Arc<Mutex<Vec<(String, HashMap<String, String>)>>>;

async fn feed(
    Path(page_id): Path<String>,
    State(seen): State<Seen>,
    Form(form): Form<HashMap<String, String>>,
) -> Json<Value> {
    let token = form.get("access_token").cloned().unwrap_or_default();
    seen.lock().unwrap().push((page_id.clone(), form));
    if page_id == "err" {
        return Json(json!({ "error": { "message": format!("invalid token {token}") } }));
    }
    let id = if page_id == "123" {
        "123_456".to_string()
    } else {
        format!("plain-{page_id}")
    };
    Json(json!({ "id": id }))
}

async fn mock_graph() -> (String, Seen) {
    let seen: Seen = Arc::new(Mutex::new(Vec::new()));
    let app = Router::new()
        .route("/{page_id}/feed", post(feed))
        .with_state(seen.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), seen)
}

#[tokio::test]
async fn publish_route_requires_a_connected_meta_page() {
    let res = app(new_state())
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/content/c-welcome/social-publish")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let value: Value = serde_json::from_slice(&body).unwrap();
    assert!(value["error"]
        .as_str()
        .unwrap()
        .contains("connect a Meta Page"));
}

#[tokio::test]
async fn empty_or_oversized_inputs_are_rejected_before_network_io() {
    let client = reqwest::Client::new();
    let base = "http://127.0.0.1:1";
    let too_long = "x".repeat(MAX_MESSAGE_CHARS + 1);

    let cases: [(&str, &str, &str); 7] = [
        ("", "page-token", "hello"),
        ("   ", "page-token", "hello"),
        ("123", "", "hello"),
        ("123", "   ", "hello"),
        ("123", "page-token", ""),
        ("123", "page-token", "   "),
        ("123", "page-token", too_long.as_str()),
    ];

    for (page_id, token, message) in cases {
        let result = publish_facebook_page(&client, base, page_id, token, message, None).await;
        assert!(
            result.is_err(),
            "expected rejection for page_id={page_id:?} token={token:?} message_len={}",
            message.chars().count()
        );
    }
}

#[tokio::test]
async fn page_post_url_builds_a_permalink() {
    assert_eq!(
        facebook_post_url("123", "456"),
        "https://www.facebook.com/123/posts/456"
    );
}

#[tokio::test]
async fn publishes_with_message_and_link_and_returns_the_permalink() {
    let (base, seen) = mock_graph().await;
    let client = reqwest::Client::new();

    let result = publish_facebook_page(
        &client,
        &base,
        "  123  ",
        "  page-token  ",
        "  Hello world  ",
        Some("  https://example.com/post  "),
    )
    .await
    .unwrap();

    assert_eq!(result.platform, "facebook");
    assert_eq!(result.external_id, "123_456");
    assert_eq!(result.url, "https://www.facebook.com/123/posts/456");
    assert_eq!(result.published_at.len(), 20);

    let seen = seen.lock().unwrap();
    let (page_id, form) = &seen[0];
    assert_eq!(page_id, "123");
    assert_eq!(form["message"], "Hello world");
    assert_eq!(form["link"], "https://example.com/post");
    assert_eq!(form["access_token"], "page-token");
}

#[tokio::test]
async fn plain_graph_id_falls_back_to_the_direct_url_and_empty_link_is_omitted() {
    let (base, seen) = mock_graph().await;
    let client = reqwest::Client::new();

    let result = publish_facebook_page(
        &client,
        &base,
        "999",
        "page-token",
        "Plain post",
        Some("   "),
    )
    .await
    .unwrap();

    assert_eq!(result.external_id, "plain-999");
    assert_eq!(result.url, "https://www.facebook.com/plain-999");

    let seen = seen.lock().unwrap();
    let (_, form) = &seen[0];
    assert_eq!(form["message"], "Plain post");
    assert!(!form.contains_key("link"));
}

#[tokio::test]
async fn graph_errors_never_echo_the_page_token() {
    let (base, _) = mock_graph().await;
    let client = reqwest::Client::new();

    let error = publish_facebook_page(&client, &base, "err", "super-secret-token", "hi", None)
        .await
        .unwrap_err();

    assert!(error.contains("facebook publish failed"), "{error}");
    assert!(!error.contains("super-secret-token"), "{error}");
    assert!(error.contains("[redacted]"), "{error}");
}
