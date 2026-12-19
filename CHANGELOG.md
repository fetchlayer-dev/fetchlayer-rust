# Changelog

## 0.1.0 (2026-12-19)

First release.

- 41 platforms plus the account endpoint: 306 endpoints, each a typed async method with typed request and response structs, generated from FetchLayer's OpenAPI specs and checked against live responses.
- `Client` with builder (API key, base URL, timeout, retry policy, user agent, custom `reqwest::Client`), `Client::from_env()`.
- Typed errors: `Error::Api` with the API's `ErrorCode`, `retryable`, `Retry-After` and request id.
- Automatic retries on 429/503 that honour `Retry-After`.
- `timeoutMs` filled in from the client timeout on endpoints that take it.
- Cursor pagination as streams (`*_pages`, `.items()`), including X/Twitter `partialResults`.
- `/media` endpoints return `Media` (bytes, content type, filename).
- Optional `blocking` client; per-platform cargo features; rustls or native-tls.
