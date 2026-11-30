# Review Hub API Contract (MVP)

This contract is shared by the backend (`server/src/review.rs`) and frontend
(`app/src/pages/ReviewPage.vue`, `app/src/components/review/`).

## Principles

- The review token is shown **once** when the link is created; only its hash is stored.
- Public endpoints never require a session and never expose provider tokens or account data.
- A link is bound to one content item, one workspace, and an expiry.
- Draft/review content may be reviewed; the link does **not** publish the content.
- Default expiry: 72 hours. Maximum: 720 hours (30 days).

## Internal endpoints

### `POST /api/content/{id}/review-links`

Auth: `content.publish` (and the content must be in the active workspace).
The account's plan must include Review Hub (`agency`, `business`, or `enterprise`).

Body (all optional):
```json
{ "expiresHours": 72, "allowDownload": false }
```

Response:
```json
{
  "id": "rl-a1b2c3d4",
  "token": "64-hex-characters",
  "url": "https://huuk.teenueng.com/#/review/<token>",
  "createdAt": "2026-11-13T10:00:00Z",
  "expiresAt": "2026-11-16T10:00:00Z",
  "allowDownload": false
}
```

### `GET /api/content/{id}/review-links`

Auth: `content.publish` + active workspace.

```json
[
  {
    "id": "rl-a1b2c3d4",
    "createdAt": "...",
    "expiresAt": "...",
    "revoked": false,
    "allowDownload": false,
    "commentCount": 2,
    "decision": "approved"
  }
]
```

### `DELETE /api/review-links/{id}`

Auth: `content.publish` + active workspace. Sets `revoked=true`.
Response: `{ "ok": true }`.

## Public endpoints

### `GET /api/public/reviews`

The raw token is sent in the `X-Review-Token` header, never in the URL path or
query string, so proxy access logs cannot be replayed as review links.

```json
{
  "content": {
    "id": "c-...",
    "title": "Why slow mornings changed our year",
    "excerpt": "...",
    "body": "# Markdown body",
    "kind": "article",
    "heroImageUrl": "",
    "version": 3,
    "updatedAt": "2026-11-13T09:00:00Z",
    "author": "Studio Owner"
  },
  "workspaceName": "Huuk Studio",
  "expiresAt": "...",
  "allowDownload": false,
  "decision": null,
  "decisionNote": "",
  "decidedAt": null,
  "comments": [
    {
      "id": "rc-...",
      "authorName": "คุณลูกค้า",
      "body": "ตรงนี้ขอแก้ headline หน่อย",
      "createdAt": "..."
    }
  ]
}
```

Unknown, revoked, or expired tokens return `404` (`{"error":"review not found"}`).

### `POST /api/public/reviews/comments`

Header: `X-Review-Token: <token>`

```json
{ "authorName": "คุณลูกค้า", "body": "ขอแก้ headline" }
```

Response:
```json
{
  "comment": {
    "id": "rc-...",
    "authorName": "คุณลูกค้า",
    "body": "ขอแก้ headline",
    "createdAt": "..."
  }
}
```

Limits: `authorName` 1–80 chars, `body` 1–4000 chars, max 500 comments per link.

### `POST /api/public/reviews/decision`

Header: `X-Review-Token: <token>`

```json
{ "decision": "approved", "note": "อนุมัติแล้ว" }
```

`decision` must be `approved` or `changes_requested`. Note max 2000 chars.

Response:
```json
{ "decision": "approved", "decisionNote": "อนุมัติแล้ว", "decidedAt": "..." }
```

## Storage

- `Store.reviews: Vec<ReviewLink>`
- Snapshot field `reviews` with `#[serde(default)]` (old snapshots load empty).
- Store only `token_hash = store::session_key(token)`.
- `clear_workspace_data` removes reviews for the deleted workspace.
- Snapshot tests must assert the raw token does not appear in serialized bytes.

## Frontend

- Public route: `/#/review/:token`, `meta: { standalone: true, public: true }`.
  The token stays in the URL fragment (not sent to the server); API calls send
  it in the `X-Review-Token` header.
- Page renders the markdown body with `renderMarkdown`, comments, and two actions:
  approve / request changes.
- Internal share modal lives in `app/src/components/review/ReviewShareModal.vue` and
  is opened from the Content Studio header when `can('content.publish')`.
- Use the app's existing `api` abstraction; implement both HTTP and mock methods.
