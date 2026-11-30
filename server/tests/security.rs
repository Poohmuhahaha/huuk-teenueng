use std::collections::BTreeSet;
use std::path::PathBuf;

use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, Request, StatusCode};
use content_planner_server::error::AppJson;
use content_planner_server::handlers::{
    upload_brand_image, upload_font, FontUploadBody, ImageUploadBody,
};
use content_planner_server::{app, new_state};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn post_json(
    app: axum::Router,
    uri: &str,
    ip: &str,
    body: serde_json::Value,
) -> axum::response::Response {
    app.oneshot(
        Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("x-forwarded-for", ip)
            .body(Body::from(body.to_string()))
            .unwrap(),
    )
    .await
    .unwrap()
}

async fn body_json(res: axum::response::Response) -> serde_json::Value {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn cors_does_not_reflect_arbitrary_origins() {
    let app = app(new_state());
    let res = app
        .oneshot(
            Request::builder()
                .method("OPTIONS")
                .uri("/api/health")
                .header("origin", "https://evil.example")
                .header("access-control-request-method", "GET")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert!(
        res.headers().get("access-control-allow-origin").is_none(),
        "an arbitrary origin must never be reflected with credentials"
    );
}

#[tokio::test]
async fn auth_endpoints_are_rate_limited_per_ip() {
    let app = app(new_state());
    let body = serde_json::json!({
        "oldPassword": "not-the-password",
        "newPassword": "longenough123"
    });

    // The limiter runs before authentication, so these are all 401 until the
    // per-IP budget is exhausted.
    for _ in 0..20 {
        let res = post_json(
            app.clone(),
            "/api/auth/change-password",
            "203.0.113.10",
            body.clone(),
        )
        .await;
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    let limited = post_json(
        app.clone(),
        "/api/auth/change-password",
        "203.0.113.10",
        body.clone(),
    )
    .await;
    assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body_json(limited).await["error_code"], "TOO_MANY_REQUESTS");

    // Another client IP keeps its own bucket.
    let other = post_json(app, "/api/auth/change-password", "203.0.113.11", body).await;
    assert_eq!(other.status(), StatusCode::UNAUTHORIZED);
}

fn upload_temp_dir(prefix: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "{prefix}-{}",
        content_planner_server::store::random_hex(8)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn png_data(width: u32, height: u32) -> String {
    let mut bytes = vec![0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
    base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes)
}

#[tokio::test]
async fn local_brand_image_uploads_never_overwrite_duplicate_names() {
    let dir = upload_temp_dir("huuk-image-race");
    let state = new_state();
    state.write().await.images_dir = Some(dir.clone());
    let data = png_data(64, 64);

    let mut urls = BTreeSet::new();
    let first = upload_brand_image(
        State(state.clone()),
        HeaderMap::new(),
        AppJson(ImageUploadBody {
            name: "Race Logo.png".into(),
            data: data.clone(),
            kind: "logo".into(),
        }),
    )
    .await
    .unwrap()
    .0;
    urls.insert(first["url"].as_str().unwrap().to_string());

    let second = upload_brand_image(
        State(state.clone()),
        HeaderMap::new(),
        AppJson(ImageUploadBody {
            name: "Race Logo.png".into(),
            data: data.clone(),
            kind: "logo".into(),
        }),
    )
    .await
    .unwrap()
    .0;
    urls.insert(second["url"].as_str().unwrap().to_string());

    assert!(urls.contains("/api/brand/images/race-logo.png"));
    assert!(urls.contains("/api/brand/images/race-logo-2.png"));

    let mut tasks = Vec::new();
    for _ in 0..6 {
        let state = state.clone();
        let data = data.clone();
        tasks.push(tokio::spawn(async move {
            let uploaded = upload_brand_image(
                State(state),
                HeaderMap::new(),
                AppJson(ImageUploadBody {
                    name: "Race Logo.png".into(),
                    data,
                    kind: "logo".into(),
                }),
            )
            .await
            .unwrap()
            .0;
            uploaded["url"].as_str().unwrap().to_string()
        }));
    }
    for task in tasks {
        urls.insert(task.await.unwrap());
    }

    assert_eq!(urls.len(), 8, "every concurrent upload gets its own URL");
    let entries: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_type().unwrap().is_file())
        .collect();
    assert_eq!(entries.len(), 8, "no duplicate upload overwrote a file");
    for entry in entries {
        assert!(entry.metadata().unwrap().len() > 0);
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn local_brand_font_uploads_never_overwrite_duplicate_names() {
    let dir = upload_temp_dir("huuk-font-race");
    let state = new_state();
    state.write().await.fonts_dir = Some(dir.clone());
    let data = base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        b"wOF2race-font-payload",
    );

    let mut names = BTreeSet::new();
    let mut tasks = Vec::new();
    for _ in 0..8 {
        let state = state.clone();
        let data = data.clone();
        tasks.push(tokio::spawn(async move {
            upload_font(
                State(state),
                HeaderMap::new(),
                AppJson(FontUploadBody {
                    name: "Race Font.woff2".into(),
                    data,
                }),
            )
            .await
            .unwrap()
            .0
        }));
    }
    for task in tasks {
        for asset in task.await.unwrap() {
            if asset.name.starts_with("race-font") {
                names.insert(asset.name);
            }
        }
    }

    assert_eq!(names.len(), 8, "every concurrent upload gets its own name");
    assert!(names.contains("race-font.woff2"));
    assert!(!names.contains("race-font-1.woff2"), "suffixes start at 2");
    let files = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|entry| {
            entry.file_type().unwrap().is_file()
                && entry.path().extension().and_then(|ext| ext.to_str()) == Some("woff2")
        })
        .count();
    assert_eq!(files, 8, "no duplicate upload overwrote a file");
    std::fs::remove_dir_all(&dir).ok();
}
