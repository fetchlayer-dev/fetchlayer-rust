//! The async client, its builder and the retry policy.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use reqwest::header::{
    HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE, RANGE, RETRY_AFTER, USER_AGENT,
};
use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{ApiError, Error, ErrorCode, Result};

/// The production API.
pub const DEFAULT_BASE_URL: &str = "https://api.fetchlayer.dev/";
/// Environment variable [`Client::from_env`] reads the API key from.
pub const API_KEY_ENV: &str = "FETCHLAYER_API_KEY";
/// Environment variable [`Client::from_env`] reads an optional base URL from.
pub const BASE_URL_ENV: &str = "FETCHLAYER_BASE_URL";
/// Default time limit for one attempt of a request.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);

const SDK_USER_AGENT: &str = concat!("fetchlayer-rust/", env!("CARGO_PKG_VERSION"));
// The range the API accepts for timeoutMs.
const TIMEOUT_MS_MIN: u128 = 1_000;
const TIMEOUT_MS_MAX: u128 = 120_000;
// Extra time the HTTP layer allows on top of an explicit timeoutMs, so the API's
// own (slightly earlier) answer always arrives first.
const TIMEOUT_MS_GRACE: Duration = Duration::from_secs(5);

/// When and how often a failed call is repeated.
///
/// The default repeats a call up to 2 times when the API answers **429** or
/// **503** with `retryable: true` (a 503 without a body also counts; a 429
/// without the flag does not). It waits as long
/// as the `Retry-After` header says. Without that header it backs off
/// exponentially from 1 s. A 503 is never billed, so these retries cost
/// nothing. Transport errors (connection reset, timeout) are not retried by
/// default, because the API may already have run, and billed, the request.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct RetryPolicy {
    /// How many times to repeat a call after the first attempt. `0` disables retries.
    pub max_retries: u32,
    /// HTTP statuses that may be retried.
    pub statuses: Vec<u16>,
    /// The longest single wait. A `Retry-After` longer than this is not
    /// waited out; the error is returned instead.
    pub max_wait: Duration,
    /// First backoff when the API sends no `Retry-After`; doubles each attempt.
    pub base_backoff: Duration,
    /// Also retry connection errors (not timeouts). Off by default.
    pub retry_connect_errors: bool,
    /// Also retry `503 time_limit` (the request used up its `timeoutMs`). Off by
    /// default: a retry would wait the whole time budget again.
    pub retry_time_limit: bool,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_retries: 2,
            statuses: vec![429, 503],
            max_wait: Duration::from_secs(60),
            base_backoff: Duration::from_secs(1),
            retry_connect_errors: false,
            retry_time_limit: false,
        }
    }
}

impl RetryPolicy {
    /// A policy that never retries.
    pub fn none() -> Self {
        Self {
            max_retries: 0,
            ..Self::default()
        }
    }

    /// Set [`max_retries`](Self::max_retries).
    pub fn max_retries(mut self, n: u32) -> Self {
        self.max_retries = n;
        self
    }

    /// Set [`statuses`](Self::statuses).
    pub fn statuses(mut self, statuses: impl IntoIterator<Item = u16>) -> Self {
        self.statuses = statuses.into_iter().collect();
        self
    }

    /// Set [`max_wait`](Self::max_wait).
    pub fn max_wait(mut self, d: Duration) -> Self {
        self.max_wait = d;
        self
    }

    /// Set [`base_backoff`](Self::base_backoff).
    pub fn base_backoff(mut self, d: Duration) -> Self {
        self.base_backoff = d;
        self
    }

    /// Set [`retry_connect_errors`](Self::retry_connect_errors).
    pub fn retry_connect_errors(mut self, yes: bool) -> Self {
        self.retry_connect_errors = yes;
        self
    }

    /// Set [`retry_time_limit`](Self::retry_time_limit).
    pub fn retry_time_limit(mut self, yes: bool) -> Self {
        self.retry_time_limit = yes;
        self
    }

    fn backoff(&self, attempt: u32) -> Duration {
        let exp = self.base_backoff.saturating_mul(1u32 << attempt.min(16));
        // Up to 25% jitter, so concurrent clients don't retry in lockstep.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let jitter = exp.mul_f64(f64::from(nanos % 1000) / 4000.0);
        (exp + jitter).min(self.max_wait)
    }
}

/// Builds a [`Client`]. Get one with [`Client::builder`].
#[derive(Clone)]
pub struct ClientBuilder {
    api_key: Option<String>,
    base_url: String,
    timeout: Option<Duration>,
    connect_timeout: Option<Duration>,
    retry: RetryPolicy,
    send_timeout_ms: bool,
    user_agent: Option<String>,
    http: Option<reqwest::Client>,
}

impl fmt::Debug for ClientBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientBuilder")
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("retry", &self.retry)
            .field("send_timeout_ms", &self.send_timeout_ms)
            .finish_non_exhaustive()
    }
}

impl Default for ClientBuilder {
    fn default() -> Self {
        Self {
            api_key: None,
            base_url: DEFAULT_BASE_URL.to_owned(),
            timeout: Some(DEFAULT_TIMEOUT),
            connect_timeout: Some(Duration::from_secs(15)),
            retry: RetryPolicy::default(),
            send_timeout_ms: true,
            user_agent: None,
            http: None,
        }
    }
}

impl ClientBuilder {
    /// Your FetchLayer API key (starts with `ss-`). Get one at <https://fetchlayer.dev/signin>.
    pub fn api_key(mut self, key: impl Into<String>) -> Self {
        self.api_key = Some(key.into());
        self
    }

    /// API base URL. Defaults to [`DEFAULT_BASE_URL`].
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = url.into();
        self
    }

    /// Time limit for one attempt of a request (default 120 s). Endpoints that
    /// take `timeoutMs` are sent this limit minus 5 s, so the API answers (with
    /// what it has) before your client would drop the connection.
    /// See [`send_timeout_ms`](Self::send_timeout_ms).
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// No client-side time limit. Requests then take the time they need (about
    /// 90 seconds at most on the API's side).
    pub fn no_timeout(mut self) -> Self {
        self.timeout = None;
        self
    }

    /// Time limit for opening the connection (default 15 s).
    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = Some(timeout);
        self
    }

    /// Whether to fill in `timeoutMs` from [`timeout`](Self::timeout) on
    /// requests that leave it unset (default `true`). A `timeoutMs` you set on a
    /// request always wins.
    pub fn send_timeout_ms(mut self, yes: bool) -> Self {
        self.send_timeout_ms = yes;
        self
    }

    /// The retry policy (see [`RetryPolicy`]).
    pub fn retry_policy(mut self, policy: RetryPolicy) -> Self {
        self.retry = policy;
        self
    }

    /// Shortcut for `retry_policy(RetryPolicy::default().max_retries(n))`.
    pub fn max_retries(mut self, n: u32) -> Self {
        self.retry.max_retries = n;
        self
    }

    /// Text added to the `User-Agent`, e.g. your app's name and version.
    pub fn user_agent(mut self, ua: impl Into<String>) -> Self {
        self.user_agent = Some(ua.into());
        self
    }

    /// Use your own `reqwest::Client` (custom TLS, connection pool).
    /// [`timeout`](Self::timeout) and [`connect_timeout`](Self::connect_timeout)
    /// then only apply per request; configure the rest on your client.
    pub fn http_client(mut self, client: reqwest::Client) -> Self {
        self.http = Some(client);
        self
    }

    /// Build the client. Fails when no API key was given or the base URL is invalid.
    pub fn build(self) -> Result<Client> {
        let api_key = self
            .api_key
            .filter(|k| !k.trim().is_empty())
            .ok_or_else(|| {
                Error::Config(format!(
                    "no API key: call .api_key(...) or set {API_KEY_ENV}. Get a key at https://fetchlayer.dev/signin"
                ))
            })?;
        let mut base_url = self.base_url.trim().to_owned();
        if !(base_url.starts_with("https://") || base_url.starts_with("http://")) {
            return Err(Error::Config(format!(
                "base URL must start with http:// or https://, got {base_url:?}"
            )));
        }
        if !base_url.ends_with('/') {
            base_url.push('/');
        }
        let mut auth =
            HeaderValue::from_str(&format!("Bearer {}", api_key.trim())).map_err(|_| {
                Error::Config(
                    "the API key contains characters that are not allowed in a header".into(),
                )
            })?;
        auth.set_sensitive(true);
        let ua = match &self.user_agent {
            Some(extra) => format!("{SDK_USER_AGENT} {extra}"),
            None => SDK_USER_AGENT.to_owned(),
        };
        let ua =
            HeaderValue::from_str(&ua).map_err(|_| Error::Config("invalid user agent".into()))?;
        let http = match self.http {
            Some(c) => c,
            None => {
                let mut b = reqwest::Client::builder();
                if let Some(t) = self.connect_timeout {
                    b = b.connect_timeout(t);
                }
                b.build().map_err(Error::Http)?
            }
        };
        Ok(Client {
            inner: Arc::new(Inner {
                http,
                auth,
                user_agent: ua,
                base_url,
                timeout: self.timeout,
                retry: self.retry,
                send_timeout_ms: self.send_timeout_ms,
            }),
        })
    }
}

struct Inner {
    http: reqwest::Client,
    auth: HeaderValue,
    user_agent: HeaderValue,
    base_url: String,
    timeout: Option<Duration>,
    retry: RetryPolicy,
    send_timeout_ms: bool,
}

/// The FetchLayer API client. Cheap to clone; clones share one connection pool.
///
/// ```no_run
/// # async fn run() -> fetchlayer::Result<()> {
/// let client = fetchlayer::Client::from_env()?; // reads FETCHLAYER_API_KEY
/// let page = client.reddit().search(fetchlayer::reddit::SearchRequest::new("rust async")).await?;
/// for post in page.items {
///     println!("{:?}", post.title);
/// }
/// # Ok(()) }
/// ```
#[derive(Clone)]
pub struct Client {
    inner: Arc<Inner>,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("base_url", &self.inner.base_url)
            .field("timeout", &self.inner.timeout)
            .field("retry", &self.inner.retry)
            .finish_non_exhaustive()
    }
}

/// A binary answer from a `/media` endpoint.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Media {
    /// HTTP status: 200, or 206 for a `Range` request.
    pub status: u16,
    /// `Content-Type`, e.g. `image/jpeg`.
    pub content_type: Option<String>,
    /// `Content-Range`, for a `Range` request.
    pub content_range: Option<String>,
    /// The file name from `Content-Disposition`, when sent.
    pub filename: Option<String>,
    /// The `X-Request-Id` of the response.
    pub request_id: Option<String>,
    /// The bytes.
    pub bytes: bytes::Bytes,
}

impl Client {
    /// A client with this API key and default settings.
    pub fn new(api_key: impl Into<String>) -> Result<Self> {
        Self::builder().api_key(api_key).build()
    }

    /// A client configured from the environment: `FETCHLAYER_API_KEY` (required)
    /// and `FETCHLAYER_BASE_URL` (optional).
    pub fn from_env() -> Result<Self> {
        Self::builder_from_env().build()
    }

    /// A builder preloaded from the environment, to adjust further.
    pub fn builder_from_env() -> ClientBuilder {
        let mut b = Self::builder();
        if let Ok(key) = std::env::var(API_KEY_ENV) {
            b = b.api_key(key);
        }
        if let Ok(url) = std::env::var(BASE_URL_ENV) {
            if !url.trim().is_empty() {
                b = b.base_url(url);
            }
        }
        b
    }

    /// A builder for a client with custom settings.
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    /// The base URL requests go to.
    pub fn base_url(&self) -> &str {
        &self.inner.base_url
    }

    /// The credits left on the account that owns the API key.
    #[cfg(feature = "fetchlayer")]
    pub async fn credits(&self) -> Result<f64> {
        let r = self
            .fetchlayer()
            .me_credits(crate::fetchlayer::MeCreditsRequest::new())
            .await?;
        Ok(r.credits.unwrap_or(0.0))
    }

    /// Call any JSON endpoint without types, e.g. one newer than this SDK.
    /// `path` is relative to the base URL, like `"reddit/search"`.
    pub async fn post_raw(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> Result<serde_json::Value> {
        self.post_json(path, body, false, None).await
    }

    /// `GET` any JSON endpoint without types. `query` must serialize to a flat map.
    pub async fn get_raw<Q: Serialize + ?Sized>(
        &self,
        path: &str,
        query: &Q,
    ) -> Result<serde_json::Value> {
        self.get_json(path, query).await
    }

    // ------------------------------------------------------------------ transport

    pub(crate) async fn post_json<Req, Resp>(
        &self,
        path: &str,
        req: &Req,
        supports_timeout_ms: bool,
        min_timeout: Option<Duration>,
    ) -> Result<Resp>
    where
        Req: Serialize + ?Sized,
        Resp: DeserializeOwned,
    {
        let mut body = serde_json::to_value(req)
            .map_err(|e| Error::Config(format!("could not serialize the request: {e}")))?;
        let mut attempt_timeout = match (self.inner.timeout, min_timeout) {
            (Some(t), Some(min)) => Some(t.max(min)),
            (t, _) => t,
        };
        if supports_timeout_ms {
            if let serde_json::Value::Object(map) = &mut body {
                match map.get("timeoutMs").and_then(|v| v.as_u64()) {
                    Some(ms) => {
                        // An explicit timeoutMs: let the HTTP layer wait at least that long.
                        let want = Duration::from_millis(ms) + TIMEOUT_MS_GRACE;
                        attempt_timeout = attempt_timeout.map(|t| t.max(want));
                    }
                    None if self.inner.send_timeout_ms => {
                        if let Some(t) = self.inner.timeout {
                            // Leave the API room to answer before the HTTP layer gives up.
                            let budget = t.saturating_sub(TIMEOUT_MS_GRACE);
                            let ms =
                                budget.as_millis().clamp(TIMEOUT_MS_MIN, TIMEOUT_MS_MAX) as u64;
                            map.insert("timeoutMs".into(), ms.into());
                        }
                    }
                    None => {}
                }
            }
        }
        let bytes = serde_json::to_vec(&body)
            .map_err(|e| Error::Config(format!("could not serialize the request: {e}")))?;
        let (resp, _) = self
            .send(
                Method::POST,
                path,
                |rb| {
                    rb.header(CONTENT_TYPE, "application/json")
                        .body(bytes.clone())
                },
                attempt_timeout,
            )
            .await?;
        decode(resp).await
    }

    #[allow(dead_code)] // unused when no enabled platform has the endpoint kind
    pub(crate) async fn get_json<Q, Resp>(&self, path: &str, query: &Q) -> Result<Resp>
    where
        Q: Serialize + ?Sized,
        Resp: DeserializeOwned,
    {
        let (resp, _) = self
            .send(Method::GET, path, |rb| rb.query(query), self.inner.timeout)
            .await?;
        decode(resp).await
    }

    #[allow(dead_code)] // unused when no enabled platform has the endpoint kind
    pub(crate) async fn get_media<Q>(
        &self,
        path: &str,
        query: &Q,
        range: Option<&str>,
    ) -> Result<Media>
    where
        Q: Serialize + ?Sized,
    {
        let (resp, request_id) = self
            .send(
                Method::GET,
                path,
                |rb| {
                    let rb = rb.query(query);
                    match range {
                        Some(r) => rb.header(RANGE, r),
                        None => rb,
                    }
                },
                self.inner.timeout,
            )
            .await?;
        let headers = resp.headers().clone();
        let status = resp.status().as_u16();
        let bytes = resp.bytes().await?;
        let h = |name: &str| {
            headers
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
        };
        Ok(Media {
            status,
            content_type: h("content-type"),
            content_range: h("content-range"),
            filename: h("content-disposition").and_then(|d| parse_filename(&d)),
            request_id,
            bytes,
        })
    }

    /// Send with retries. Returns the successful response and its request id.
    async fn send<F>(
        &self,
        method: Method,
        path: &str,
        build: F,
        timeout: Option<Duration>,
    ) -> Result<(reqwest::Response, Option<String>)>
    where
        F: Fn(reqwest::RequestBuilder) -> reqwest::RequestBuilder,
    {
        let url = format!("{}{}", self.inner.base_url, path.trim_start_matches('/'));
        let policy = &self.inner.retry;
        let mut attempt: u32 = 0;
        loop {
            let mut rb = self
                .inner
                .http
                .request(method.clone(), &url)
                .header(AUTHORIZATION, self.inner.auth.clone())
                .header(USER_AGENT, self.inner.user_agent.clone());
            if let Some(t) = timeout {
                rb = rb.timeout(t);
            }
            let rb = build(rb);
            let result = rb.send().await;
            let resp = match result {
                Ok(r) => r,
                Err(e) => {
                    if policy.retry_connect_errors && e.is_connect() && attempt < policy.max_retries
                    {
                        tokio::time::sleep(policy.backoff(attempt)).await;
                        attempt += 1;
                        continue;
                    }
                    return Err(Error::Http(e));
                }
            };
            let request_id = header_str(resp.headers(), "x-request-id");
            if resp.status().is_success() {
                return Ok((resp, request_id));
            }
            let err = api_error(resp, request_id).await;
            let time_limit = err.code == ErrorCode::TimeLimit && !policy.retry_time_limit;
            if attempt < policy.max_retries
                && policy.statuses.contains(&err.status)
                && err.retryable
                && !time_limit
            {
                let wait = match err.retry_after {
                    Some(d) if d > policy.max_wait => return Err(Error::Api(Box::new(err))),
                    Some(d) => d,
                    None => policy.backoff(attempt),
                };
                tokio::time::sleep(wait).await;
                attempt += 1;
                continue;
            }
            return Err(Error::Api(Box::new(err)));
        }
    }
}

fn header_str(h: &HeaderMap, name: &str) -> Option<String> {
    h.get(name).and_then(|v| v.to_str().ok()).map(str::to_owned)
}

async fn decode<T: DeserializeOwned>(resp: reqwest::Response) -> Result<T> {
    let request_id = header_str(resp.headers(), "x-request-id");
    let bytes = resp.bytes().await?;
    serde_json::from_slice(&bytes).map_err(|source| Error::Decode {
        source,
        body_snippet: snippet(&bytes),
        request_id,
    })
}

fn snippet(bytes: &[u8]) -> String {
    let end = bytes.len().min(2048);
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// Parse a `Retry-After` value: delay-seconds (integer or decimal) or an HTTP date.
pub(crate) fn parse_retry_after(v: &str) -> Option<Duration> {
    let v = v.trim();
    if let Ok(secs) = v.parse::<f64>() {
        if secs.is_finite() && secs >= 0.0 {
            return Some(Duration::from_secs_f64(secs));
        }
        return None;
    }
    let when = httpdate::parse_http_date(v).ok()?;
    Some(
        when.duration_since(std::time::SystemTime::now())
            .unwrap_or(Duration::ZERO),
    )
}

async fn api_error(resp: reqwest::Response, request_id: Option<String>) -> ApiError {
    let status = resp.status();
    let retry_after = resp
        .headers()
        .get(RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_retry_after);
    let bytes = resp.bytes().await.unwrap_or_default();
    build_api_error(status, &bytes, request_id, retry_after)
}

pub(crate) fn build_api_error(
    status: StatusCode,
    bytes: &[u8],
    request_id: Option<String>,
    retry_after: Option<Duration>,
) -> ApiError {
    let body: serde_json::Value = serde_json::from_slice(bytes).unwrap_or_else(|_| {
        if bytes.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::Value::String(snippet(bytes))
        }
    });
    let s = |k: &str| body.get(k).and_then(|v| v.as_str()).map(str::to_owned);
    let code = s("code").map(|c| ErrorCode::parse(&c)).unwrap_or_else(|| {
        ErrorCode::parse(match status.as_u16() {
            400 => "invalid_input",
            401 => "unauthorized",
            402 => "insufficient_credits",
            403 => "forbidden",
            404 => "not_found",
            429 => "quota_exceeded",
            503 => "temporarily_unavailable",
            s if s >= 500 => "internal_error",
            _ => "unknown",
        })
    });
    // Without an explicit flag, only gateway-style 5xx count as retryable. A 429
    // comes from the account's own quota or spend cap and is retried only when
    // the API says `retryable: true`.
    let default_retryable = matches!(status.as_u16(), 502 | 503 | 504);
    ApiError {
        status: status.as_u16(),
        message: s("error")
            .or_else(|| s("message"))
            .or_else(|| body.as_str().map(str::to_owned))
            .unwrap_or_else(|| status.canonical_reason().unwrap_or("error").to_owned()),
        retryable: body
            .get("retryable")
            .and_then(|v| v.as_bool())
            .unwrap_or(default_retryable),
        request_id: s("requestId").or(request_id),
        retry_after,
        missing: body
            .get("missing")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
        code,
        body,
    }
}

#[allow(dead_code)] // unused when no enabled platform has the endpoint kind
fn parse_filename(disposition: &str) -> Option<String> {
    for part in disposition.split(';') {
        let part = part.trim();
        if let Some(v) = part.strip_prefix("filename=") {
            return Some(v.trim_matches('"').to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_after_forms() {
        assert_eq!(parse_retry_after("3"), Some(Duration::from_secs(3)));
        assert_eq!(
            parse_retry_after(" 1.5 "),
            Some(Duration::from_millis(1500))
        );
        assert_eq!(parse_retry_after("-1"), None);
        assert_eq!(
            parse_retry_after("Wed, 21 Oct 2015 07:28:00 GMT"),
            Some(Duration::ZERO)
        );
        assert_eq!(parse_retry_after("soon"), None);
    }

    #[test]
    fn api_error_from_body() {
        let body = br#"{"error":"Not enough credits","status":402,"code":"insufficient_credits","retryable":false,"requestId":"req_1","missing":[]}"#;
        let e = build_api_error(StatusCode::PAYMENT_REQUIRED, body, None, None);
        assert_eq!(e.code, ErrorCode::InsufficientCredits);
        assert!(!e.retryable);
        assert_eq!(e.request_id.as_deref(), Some("req_1"));
        assert_eq!(e.message, "Not enough credits");
    }

    #[test]
    fn api_error_unknown_code_and_html() {
        let e = build_api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            br#"{"error":"x","code":"brand_new","retryable":true}"#,
            Some("hdr".into()),
            None,
        );
        assert_eq!(e.code, ErrorCode::Other("brand_new".into()));
        assert_eq!(e.request_id.as_deref(), Some("hdr"));
        let e = build_api_error(
            StatusCode::BAD_GATEWAY,
            b"<html>bad gateway</html>",
            None,
            None,
        );
        assert!(e.retryable);
        assert_eq!(e.code, ErrorCode::InternalError);
        assert_eq!(e.message, "<html>bad gateway</html>");
    }

    #[test]
    fn backoff_is_bounded() {
        let p = RetryPolicy::default()
            .base_backoff(Duration::from_secs(1))
            .max_wait(Duration::from_secs(5));
        assert!(p.backoff(0) >= Duration::from_secs(1));
        assert!(p.backoff(0) <= Duration::from_millis(1250));
        assert_eq!(p.backoff(10), Duration::from_secs(5));
    }

    #[test]
    fn builder_requires_key() {
        assert!(matches!(Client::builder().build(), Err(Error::Config(_))));
        assert!(matches!(Client::new("  "), Err(Error::Config(_))));
        assert!(matches!(
            Client::builder().api_key("k").base_url("ftp://x").build(),
            Err(Error::Config(_))
        ));
        let c = Client::builder()
            .api_key("ss-test")
            .base_url("http://localhost:1")
            .build()
            .unwrap();
        assert_eq!(c.base_url(), "http://localhost:1/");
        assert!(!format!("{c:?}").contains("ss-test"));
    }

    #[test]
    fn filename() {
        assert_eq!(
            parse_filename(r#"inline; filename="a.jpg""#).as_deref(),
            Some("a.jpg")
        );
        assert_eq!(parse_filename("attachment"), None);
    }
}
