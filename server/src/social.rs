//! Publishing to connected social accounts.
//!
//! Facebook Pages are the first supported destination: a Page post is a form
//! `POST` to `/{page-id}/feed` on the Graph API with a Page access token (a user
//! token is rejected for Page content). The caller supplies the Graph base so
//! tests and staging can point at a fake Graph, mirroring `crate::oauth`.
//!
//! Security rules:
//! - The Page token is only sent in the request form — never logged, never
//!   echoed in an error, and redacted if Graph happens to repeat it.
//! - Inputs are trimmed and validated before any network I/O.
use chrono::{SecondsFormat, Utc};
use serde_json::Value;

/// Graph's limit for a Page post message (characters, not bytes).
pub const MAX_MESSAGE_CHARS: usize = 60_000;

/// A successful publish, shaped for the API response the app consumes.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialPublishResult {
    pub platform: String,
    pub external_id: String,
    pub url: String,
    pub published_at: String,
}

/// Public permalink for a post on a Facebook Page.
pub fn facebook_post_url(page_id: &str, post_id: &str) -> String {
    format!("https://www.facebook.com/{page_id}/posts/{post_id}")
}

/// Graph returns `{page-id}_{post-id}` for Page feed posts, but plain ids are
/// possible too; only the two-part shape has a Page permalink.
fn permalink_for(graph_id: &str) -> String {
    match graph_id.split_once('_') {
        Some((id_page, id_post)) if !id_page.is_empty() && !id_post.is_empty() => {
            facebook_post_url(id_page, id_post)
        }
        _ => format!("https://www.facebook.com/{graph_id}"),
    }
}

/// Removes the Page token from any text that may reach a client.
fn redact(text: &str, page_token: &str) -> String {
    if page_token.is_empty() {
        return text.to_string();
    }
    text.replace(page_token, "[redacted]")
}

/// Publishes a text/link post to a Facebook Page and returns its permalink.
pub async fn publish_facebook_page(
    client: &reqwest::Client,
    graph_base: &str,
    page_id: &str,
    page_token: &str,
    message: &str,
    link: Option<&str>,
) -> Result<SocialPublishResult, String> {
    let page_id = page_id.trim();
    let page_token = page_token.trim();
    let message = message.trim();
    let link = link.map(str::trim).filter(|value| !value.is_empty());

    if page_id.is_empty() {
        return Err("page id is required".into());
    }
    if page_token.is_empty() {
        return Err("page token is required".into());
    }
    if message.is_empty() {
        return Err("message is required".into());
    }
    if message.chars().count() > MAX_MESSAGE_CHARS {
        return Err(format!(
            "message is too long (max {MAX_MESSAGE_CHARS} characters)"
        ));
    }

    let base = graph_base.trim().trim_end_matches('/');
    let mut form: Vec<(&str, &str)> = vec![("message", message), ("access_token", page_token)];
    if let Some(link) = link {
        form.push(("link", link));
    }

    let response = client
        .post(format!("{base}/{page_id}/feed"))
        .form(&form)
        .send()
        .await
        .map_err(|e| {
            format!(
                "facebook publish request failed: {}",
                redact(&e.to_string(), page_token)
            )
        })?;

    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|_| format!("facebook publish response was not JSON (HTTP {status})"))?;

    if let Some(error) = body.get("error") {
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("unknown Meta error");
        return Err(format!(
            "facebook publish failed: {}",
            redact(message, page_token)
        ));
    }

    let external_id = body
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| "facebook publish response did not include a post id".to_string())?
        .to_string();

    Ok(SocialPublishResult {
        platform: "facebook".into(),
        url: permalink_for(&external_id),
        external_id,
        published_at: Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_post_url_uses_the_page_and_post_ids() {
        assert_eq!(
            facebook_post_url("123", "456"),
            "https://www.facebook.com/123/posts/456"
        );
    }

    #[test]
    fn graph_page_post_id_splits_into_a_permalink() {
        assert_eq!(
            permalink_for("123_456"),
            "https://www.facebook.com/123/posts/456"
        );
    }

    #[test]
    fn plain_graph_id_falls_back_to_the_direct_url() {
        assert_eq!(permalink_for("456"), "https://www.facebook.com/456");
    }
}
