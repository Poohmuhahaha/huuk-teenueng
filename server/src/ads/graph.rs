//! `GET`/`POST {GRAPH}{path}` helpers with Graph error mapping.

use serde_json::Value;

use crate::oauth::OauthSettings;

/// `GET {GRAPH}{path}` with the access token appended; Graph errors are mapped
/// to their message so the UI can show something actionable.
pub(crate) async fn graph_get(
    base: &str,
    oauth: &OauthSettings,
    path: &str,
    query: &[(&str, &str)],
    token: &str,
) -> Result<Value, String> {
    let res = oauth
        .http()
        .get(format!("{base}{path}"))
        .query(query)
        .query(&[("access_token", token)])
        .send()
        .await
        // `without_url` keeps the access token (a query parameter) out of the
        // error text that is logged, persisted and returned to clients.
        .map_err(|e| format!("graph request failed: {}", e.without_url()))?;
    let status = res.status();
    let body: Value = res.json().await.map_err(|e| {
        format!(
            "graph response was not JSON ({status}): {}",
            e.without_url()
        )
    })?;
    if let Some(err) = body.get("error") {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("unknown Meta error");
        return Err(format!("graph error: {msg}"));
    }
    Ok(body)
}

/// Follows `paging.next` for a list endpoint until `max_items` or the end of
/// the pages. Each page is bounded by `page_limit`.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn graph_get_paged(
    base: &str,
    oauth: &OauthSettings,
    path: &str,
    query: &[(&str, &str)],
    token: &str,
    page_limit: usize,
    max_items: usize,
) -> Result<Vec<Value>, String> {
    let mut items: Vec<Value> = Vec::new();
    let mut next: Option<String> = None;
    loop {
        let body = match next.take() {
            Some(url) => graph_get_url(oauth, &url).await?,
            None => {
                let limit = page_limit.to_string();
                let mut page_query = query.to_vec();
                page_query.push(("limit", limit.as_str()));
                graph_get(base, oauth, path, &page_query, token).await?
            }
        };
        let Some(rows) = body.get("data").and_then(Value::as_array) else {
            return Err(format!("{path} response is missing its data array"));
        };
        items.extend(rows.iter().cloned());
        if items.len() >= max_items {
            items.truncate(max_items);
            break;
        }
        next = body
            .get("paging")
            .and_then(|paging| paging.get("next"))
            .and_then(Value::as_str)
            .map(str::to_string);
        if next.is_none() {
            break;
        }
    }
    Ok(items)
}

/// `GET` an absolute Graph URL (a `paging.next` link; the token is already in
/// the query string).
async fn graph_get_url(oauth: &OauthSettings, url: &str) -> Result<Value, String> {
    let res = oauth
        .http()
        .get(url)
        .send()
        .await
        .map_err(|e| format!("graph request failed: {}", e.without_url()))?;
    let status = res.status();
    let body: Value = res.json().await.map_err(|e| {
        format!(
            "graph response was not JSON ({status}): {}",
            e.without_url()
        )
    })?;
    if let Some(err) = body.get("error") {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("unknown Meta error");
        return Err(format!("graph error: {msg}"));
    }
    Ok(body)
}

/// `POST {GRAPH}{path}` with form fields + token. Returns the response body.
pub(crate) async fn graph_post(
    base: &str,
    oauth: &OauthSettings,
    path: &str,
    fields: &[(&str, String)],
    token: &str,
) -> Result<Value, String> {
    let form: Vec<(&str, &str)> = fields
        .iter()
        .map(|(k, v)| (*k, v.as_str()))
        .chain(std::iter::once(("access_token", token)))
        .collect();
    let res = oauth
        .http()
        .post(format!("{base}{path}"))
        .form(&form)
        .send()
        .await
        .map_err(|e| format!("graph request failed: {}", e.without_url()))?;
    let status = res.status();
    let body: Value = res.json().await.map_err(|e| {
        format!(
            "graph response was not JSON ({status}): {}",
            e.without_url()
        )
    })?;
    if let Some(err) = body.get("error") {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("unknown Meta error");
        return Err(format!("graph error: {msg}"));
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn paged_get_follows_next_and_caps_items() {
        use axum::{routing::get, Json, Router};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let base = format!("http://{addr}");
        let next = format!("{base}/items?page=2");
        let app = Router::new().route(
            "/items",
            get(move |uri: axum::http::Uri| {
                let next = next.clone();
                async move {
                    if uri.query().unwrap_or_default().contains("page=2") {
                        Json(serde_json::json!({ "data": [{ "id": 2 }] }))
                    } else {
                        Json(serde_json::json!({
                            "data": [{ "id": 1 }],
                            "paging": { "next": next }
                        }))
                    }
                }
            }),
        );
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        let mut oauth = OauthSettings::from_env();
        oauth.set_graph_base(&base);
        let items = graph_get_paged(&base, &oauth, "/items", &[], "token", 1, 10)
            .await
            .unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["id"], 1);
        assert_eq!(items[1]["id"], 2);

        // The cap stops after the first page.
        let capped = graph_get_paged(&base, &oauth, "/items", &[], "token", 1, 1)
            .await
            .unwrap();
        assert_eq!(capped.len(), 1);
    }
}
