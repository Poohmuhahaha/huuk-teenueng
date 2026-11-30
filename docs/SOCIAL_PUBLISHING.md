# Meta Facebook Page Publishing (MVP)

The first social-publishing driver posts a text/link update to the Facebook Page
connected to the active workspace. It does **not** publish to Instagram,
TikTok, YouTube, or scheduled social posts yet.

## Requirements

- Account plan: `agency`, `business`, or `enterprise`
- A connected Meta Page with a stored Page token (`/api/oauth/meta/start`)
- Permission: `content.publish`

## Endpoint

```http
POST /api/content/{id}/social-publish
Content-Type: application/json

{
  "platform": "facebook",
  "message": "Optional override; defaults to title + excerpt",
  "link": "https://example.com/post"
}
```

`platform` defaults to `facebook`; any other value returns `400`.

Success:

```json
{
  "platform": "facebook",
  "externalId": "1234567890_9876543210",
  "url": "https://www.facebook.com/1234567890/posts/9876543210",
  "publishedAt": "2026-11-13T12:34:56Z"
}
```

Common errors:

- `400` — no connected Meta Page, missing Page token, empty/oversized message,
  unsupported platform
- `403` — plan does not include social publishing
- `404` — content not in the active workspace

## Safety

- The Page token is sent only in the Graph form body; it is never returned or
  logged, and Graph error messages are redacted if they echo it.
- The content status is not changed; this is a separate publish action.
- There is no automatic retry and no provider webhook yet. A failed request
  returns the safe error to the user.
