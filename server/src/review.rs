//! Review Hub: shareable public review links for content items.
//!
//! Internal endpoints create/list/revoke links; public endpoints resolve the
//! raw token to its bound content, collect comments, and record the client's
//! decision. Only the token *hash* is stored (`store::session_key`), so a
//! snapshot never carries a usable review URL.
use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    billing,
    error::{ApiError, AppJson},
    handlers::{active_workspace_id, require_perm},
    model::{ReviewComment, ReviewLink},
    store::{session_key, session_token, uid, Store},
    AppState,
};

/// Default link lifetime: three days.
pub const DEFAULT_EXPIRES_HOURS: i64 = 72;
/// Hard cap: 30 days.
pub const MAX_EXPIRES_HOURS: i64 = 720;
pub const MAX_COMMENTS_PER_LINK: usize = 500;
/// Maximum shareable links kept per content item (prevents unbounded growth).
pub const MAX_LINKS_PER_CONTENT: usize = 20;
pub const MAX_AUTHOR_NAME_CHARS: usize = 80;
pub const MAX_COMMENT_BODY_CHARS: usize = 4000;
pub const MAX_DECISION_NOTE_CHARS: usize = 2000;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateReviewBody {
    pub expires_hours: Option<i64>,
    pub allow_download: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReviewCommentBody {
    pub author_name: String,
    pub body: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReviewDecisionBody {
    pub decision: String,
    pub note: String,
}

fn now_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn iso_after_hours(hours: i64) -> String {
    (Utc::now() + Duration::hours(hours)).to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn review_not_found() -> ApiError {
    ApiError::not_found("review not found")
}

/// Public review endpoints take the bearer token in a header, never in the
/// URL path/query: proxy access logs must not be replayable as review links.
fn review_token(headers: &HeaderMap) -> Result<String, ApiError> {
    let token = headers
        .get("x-review-token")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty() && value.len() <= 128)
        .ok_or_else(review_not_found)?;
    Ok(token.to_string())
}

fn is_expired(link: &ReviewLink) -> bool {
    DateTime::parse_from_rfc3339(&link.expires_at)
        .map(|expires| expires.with_timezone(&Utc) <= Utc::now())
        .unwrap_or(true)
}

/// Index of the link a raw token resolves to, only while it is usable
/// (unknown, revoked, and expired links all look the same to the public).
fn active_link_index(store: &Store, token: &str) -> Option<usize> {
    let hash = session_key(token);
    store
        .reviews
        .iter()
        .position(|link| link.token_hash == hash && !link.revoked && !is_expired(link))
}

/// True when `content_id` exists and belongs to `workspace_id`.
fn content_in_workspace(store: &Store, content_id: &str, workspace_id: &str) -> bool {
    store.content.iter().any(|c| c.id == content_id)
        && Store::scoped_workspace(&store.content_workspace, content_id) == workspace_id
}

fn actor_name(store: &Store, email: Option<&str>) -> String {
    if let Some(name) = email
        .and_then(|email| store.accounts.get(email))
        .map(|account| account.name.trim())
        .filter(|name| !name.is_empty())
    {
        return name.to_string();
    }
    let owner = store.setup.owner.trim();
    if owner.is_empty() {
        "Studio".to_string()
    } else {
        owner.to_string()
    }
}

fn comment_json(comment: &ReviewComment) -> Value {
    json!({
        "id": comment.id,
        "authorName": comment.author_name,
        "body": comment.body,
        "createdAt": comment.created_at,
    })
}

/// `POST /api/content/{id}/review-links`
pub async fn create_review_link(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    AppJson(body): AppJson<CreateReviewBody>,
) -> Result<Json<Value>, ApiError> {
    let mut store = s.write().await;
    let account = require_perm(&mut store, &headers, "content.publish")?;
    let ws_id = active_workspace_id(&store, &headers)?;
    let existing_links = store
        .reviews
        .iter()
        .filter(|link| link.content_id == id && link.workspace_id == ws_id)
        .count();
    if existing_links >= MAX_LINKS_PER_CONTENT {
        return Err(ApiError::bad_request(&format!(
            "this content already has the maximum of {MAX_LINKS_PER_CONTENT} review links"
        )));
    }
    // Entitlements belong to the workspace (the paying owner), not to whichever
    // member happens to click the button.
    if let Some(email) = account.as_deref() {
        let caller_plan = store
            .accounts
            .get(email)
            .map(|account| account.plan.as_str())
            .unwrap_or("free");
        let plan = store.workspace_owner_plan(&ws_id, caller_plan);
        if !billing::allows_review_hub(&plan) {
            return Err(ApiError::forbidden(
                "the review hub is not included in this plan",
            ));
        }
    }
    if !content_in_workspace(&store, &id, &ws_id) {
        return Err(ApiError::not_found("content not found"));
    }

    let hours = body.expires_hours.unwrap_or(DEFAULT_EXPIRES_HOURS);
    if !(1..=MAX_EXPIRES_HOURS).contains(&hours) {
        return Err(ApiError::bad_request(&format!(
            "expiresHours must be between 1 and {MAX_EXPIRES_HOURS}"
        )));
    }

    let token = session_token();
    let created_at = now_iso();
    let expires_at = iso_after_hours(hours);
    let link = ReviewLink {
        id: uid("rl"),
        token_hash: session_key(&token),
        workspace_id: ws_id,
        content_id: id,
        created_by: actor_name(&store, account.as_deref()),
        created_at: created_at.clone(),
        expires_at: expires_at.clone(),
        revoked: false,
        revoked_at: None,
        allow_download: body.allow_download,
        comments: Vec::new(),
        decision: None,
        decision_note: String::new(),
        decided_at: None,
        decided_version: None,
    };
    let id = link.id.clone();
    store.reviews.push(link);

    let url = format!(
        "{}/#/review/{}",
        store.oauth.frontend_url.trim_end_matches('/'),
        token
    );
    Ok(Json(json!({
        "id": id,
        "token": token,
        "url": url,
        "createdAt": created_at,
        "expiresAt": expires_at,
        "allowDownload": body.allow_download,
    })))
}

/// `GET /api/content/{id}/review-links` — metadata only, never raw tokens.
pub async fn list_review_links(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Vec<Value>>, ApiError> {
    let mut store = s.write().await;
    require_perm(&mut store, &headers, "content.publish")?;
    let ws_id = active_workspace_id(&store, &headers)?;
    if !content_in_workspace(&store, &id, &ws_id) {
        return Err(ApiError::not_found("content not found"));
    }

    let mut links: Vec<&ReviewLink> = store
        .reviews
        .iter()
        .filter(|link| link.workspace_id == ws_id && link.content_id == id)
        .collect();
    links.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(Json(
        links
            .into_iter()
            .map(|link| {
                json!({
                    "id": link.id,
                    "createdAt": link.created_at,
                    "expiresAt": link.expires_at,
                    "revoked": link.revoked,
                    "allowDownload": link.allow_download,
                    "commentCount": link.comments.len(),
                    "decision": link.decision,
                    "decisionVersion": link.decided_version,
                })
            })
            .collect(),
    ))
}

/// `DELETE /api/review-links/{id}` — revokes (keeps the audit row/comments).
pub async fn revoke_review_link(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let mut store = s.write().await;
    require_perm(&mut store, &headers, "content.publish")?;
    let ws_id = active_workspace_id(&store, &headers)?;
    let link = store
        .reviews
        .iter_mut()
        .find(|link| link.id == id && link.workspace_id == ws_id)
        .ok_or_else(|| ApiError::not_found("review link not found"))?;
    link.revoked = true;
    link.revoked_at = Some(now_iso());
    Ok(Json(json!({ "ok": true })))
}

/// `GET /api/public/reviews` — no session; token arrives in `X-Review-Token`.
pub async fn get_public_review(
    State(s): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let token = review_token(&headers)?;
    let store = s.read().await;
    let index = active_link_index(&store, &token).ok_or_else(review_not_found)?;
    let link = &store.reviews[index];
    if !content_in_workspace(&store, &link.content_id, &link.workspace_id) {
        return Err(review_not_found());
    }
    let content = store
        .content
        .iter()
        .find(|content| content.id == link.content_id)
        .ok_or_else(review_not_found)?;
    let workspace_name = store
        .workspace(&link.workspace_id)
        .map(|workspace| workspace.name.clone())
        .ok_or_else(review_not_found)?;
    let comments: Vec<Value> = link.comments.iter().map(comment_json).collect();

    Ok(Json(json!({
        "content": {
            "id": content.id,
            "title": content.title,
            "excerpt": content.excerpt,
            "body": content.body,
            "kind": content.kind,
            "heroImageUrl": content.hero_image_url,
            "version": content.version,
            "updatedAt": content.updated_at,
            "author": content.author,
        },
        "workspaceName": workspace_name,
        "expiresAt": link.expires_at,
        "allowDownload": link.allow_download,
        "decision": link.decision,
        "decisionNote": link.decision_note,
        "decidedAt": link.decided_at,
        "decisionVersion": link.decided_version,
        "decisionStale": link
            .decided_version
            .is_some_and(|version| version != content.version),
        "comments": comments,
    })))
}

/// `POST /api/public/reviews/comments` — token arrives in `X-Review-Token`.
pub async fn add_public_review_comment(
    State(s): State<AppState>,
    headers: HeaderMap,
    AppJson(body): AppJson<ReviewCommentBody>,
) -> Result<Json<Value>, ApiError> {
    let token = review_token(&headers)?;
    let mut store = s.write().await;
    let index = active_link_index(&store, &token).ok_or_else(review_not_found)?;

    let author_name = body.author_name.trim();
    if author_name.is_empty() {
        return Err(ApiError::bad_request("authorName is required"));
    }
    if author_name.chars().count() > MAX_AUTHOR_NAME_CHARS {
        return Err(ApiError::bad_request(&format!(
            "authorName must be at most {MAX_AUTHOR_NAME_CHARS} characters"
        )));
    }
    let text = body.body.trim();
    if text.is_empty() {
        return Err(ApiError::bad_request("body is required"));
    }
    if text.chars().count() > MAX_COMMENT_BODY_CHARS {
        return Err(ApiError::bad_request(&format!(
            "body must be at most {MAX_COMMENT_BODY_CHARS} characters"
        )));
    }
    if store.reviews[index].comments.len() >= MAX_COMMENTS_PER_LINK {
        return Err(ApiError::bad_request("comment limit reached for this link"));
    }

    let comment = ReviewComment {
        id: uid("rc"),
        author_name: author_name.to_string(),
        body: text.to_string(),
        created_at: now_iso(),
    };
    store.reviews[index].comments.push(comment.clone());
    Ok(Json(json!({ "comment": comment_json(&comment) })))
}

/// `POST /api/public/reviews/decision` — token arrives in `X-Review-Token`.
pub async fn submit_public_review_decision(
    State(s): State<AppState>,
    headers: HeaderMap,
    AppJson(body): AppJson<ReviewDecisionBody>,
) -> Result<Json<Value>, ApiError> {
    let token = review_token(&headers)?;
    let mut store = s.write().await;
    let index = active_link_index(&store, &token).ok_or_else(review_not_found)?;

    let decision = body.decision.trim();
    if !matches!(decision, "approved" | "changes_requested") {
        return Err(ApiError::bad_request(
            "decision must be approved or changes_requested",
        ));
    }
    let note = body.note.trim();
    if note.chars().count() > MAX_DECISION_NOTE_CHARS {
        return Err(ApiError::bad_request(&format!(
            "note must be at most {MAX_DECISION_NOTE_CHARS} characters"
        )));
    }

    if store.reviews[index].decision.is_some() {
        return Err(ApiError::conflict(
            "a decision is already recorded for this link; create a new review link to re-review",
        ));
    }
    let decided_at = now_iso();
    let content_id = store.reviews[index].content_id.clone();
    let decided_version = store
        .content
        .iter()
        .find(|content| content.id == content_id)
        .map(|content| content.version);
    let link = &mut store.reviews[index];
    link.decision = Some(decision.to_string());
    link.decision_note = note.to_string();
    link.decided_at = Some(decided_at.clone());
    link.decided_version = decided_version;
    Ok(Json(json!({
        "decision": decision,
        "decisionNote": note,
        "decidedAt": decided_at,
        "decisionVersion": decided_version,
    })))
}
