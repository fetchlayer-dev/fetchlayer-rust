//! Retry rules and request shaping, against a local mock server (no network).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use fetchlayer::{Client, ErrorCode, RetryPolicy};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// One canned answer: status, extra headers, body.
type Canned = (u16, Vec<(&'static str, &'static str)>, &'static str);

/// Serves `answers` in order (the last one repeats) and records each request body.
async fn mock(answers: Vec<Canned>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen2 = seen.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            // Read headers, then the body by Content-Length.
            let body = loop {
                let n = sock.read(&mut chunk).await.unwrap_or(0);
                if n == 0 {
                    break String::new();
                }
                buf.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&buf).to_string();
                if let Some(end) = text.find("\r\n\r\n") {
                    let len = text[..end]
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            k.eq_ignore_ascii_case("content-length")
                                .then(|| v.trim().parse::<usize>().ok())?
                        })
                        .unwrap_or(0);
                    while buf.len() < end + 4 + len {
                        let n = sock.read(&mut chunk).await.unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                    }
                    break String::from_utf8_lossy(&buf[end + 4..]).to_string();
                }
            };
            let i = {
                let mut s = seen2.lock().unwrap();
                s.push(body);
                s.len() - 1
            };
            let (status, headers, body) = answers
                .get(i)
                .unwrap_or_else(|| answers.last().unwrap())
                .clone();
            let mut resp = format!(
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\nx-request-id: req-{i}\r\n",
                body.len()
            );
            for (k, v) in headers {
                resp.push_str(&format!("{k}: {v}\r\n"));
            }
            resp.push_str("\r\n");
            resp.push_str(body);
            let _ = sock.write_all(resp.as_bytes()).await;
            let _ = sock.shutdown().await;
        }
    });
    (format!("http://{addr}/"), seen)
}

fn client(base: &str) -> Client {
    Client::builder()
        .api_key("ss-test")
        .base_url(base)
        .timeout(Duration::from_secs(30))
        .retry_policy(
            RetryPolicy::default()
                .max_retries(2)
                .base_backoff(Duration::from_millis(10)),
        )
        .build()
        .unwrap()
}

const OK: &str = r#"{"credits": 5}"#;

async fn call(c: &Client) -> fetchlayer::Result<serde_json::Value> {
    c.post_raw("x/y", &serde_json::json!({"q": 1})).await
}

#[tokio::test]
async fn retries_503_marked_retryable_honouring_retry_after() {
    let (base, seen) = mock(vec![
        (
            503,
            vec![("retry-after", "0")],
            r#"{"error":"busy","code":"accounts_unavailable","retryable":true,"requestId":"a"}"#,
        ),
        (200, vec![], OK),
    ])
    .await;
    let v = call(&client(&base)).await.unwrap();
    assert_eq!(v["credits"], 5);
    assert_eq!(seen.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn retries_429_only_when_retryable_true() {
    let (base, seen) = mock(vec![
        (
            429,
            vec![("retry-after", "0")],
            r#"{"error":"slow down","code":"quota_exceeded","retryable":true,"requestId":"a"}"#,
        ),
        (200, vec![], OK),
    ])
    .await;
    call(&client(&base)).await.unwrap();
    assert_eq!(seen.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn does_not_retry_429_retryable_false() {
    let (base, seen) = mock(vec![(
        429,
        vec![("retry-after", "0")],
        r#"{"error":"quota","code":"quota_exceeded","retryable":false,"requestId":"a"}"#,
    )])
    .await;
    let e = call(&client(&base)).await.unwrap_err();
    assert_eq!(e.code(), Some(&ErrorCode::QuotaExceeded));
    assert!(!e.is_retryable());
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn does_not_retry_429_without_flag() {
    let (base, seen) = mock(vec![(429, vec![], "")]).await;
    let e = call(&client(&base)).await.unwrap_err();
    assert_eq!(e.status(), Some(429));
    assert!(!e.is_retryable());
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn does_not_retry_time_limit() {
    let (base, seen) = mock(vec![(
        503,
        vec![],
        r#"{"error":"out of time","code":"time_limit","retryable":true,"requestId":"a"}"#,
    )])
    .await;
    let e = call(&client(&base)).await.unwrap_err();
    assert_eq!(e.code(), Some(&ErrorCode::TimeLimit));
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn gives_up_after_max_retries_and_keeps_error_details() {
    let (base, seen) = mock(vec![(
        503,
        vec![("retry-after", "0")],
        r#"{"error":"busy","code":"search_unavailable","retryable":true,"requestId":"rid-9"}"#,
    )])
    .await;
    let e = call(&client(&base)).await.unwrap_err();
    assert_eq!(seen.lock().unwrap().len(), 3); // 1 + 2 retries
    let api = e.api().unwrap();
    assert_eq!(api.code, ErrorCode::SearchUnavailable);
    assert_eq!(api.request_id.as_deref(), Some("rid-9"));
    assert_eq!(api.retry_after, Some(Duration::ZERO));
}

#[tokio::test]
async fn does_not_wait_out_a_retry_after_longer_than_max_wait() {
    let (base, seen) = mock(vec![(
        503,
        vec![("retry-after", "3600")],
        r#"{"error":"busy","code":"x","retryable":true,"requestId":"a"}"#,
    )])
    .await;
    let e = call(&client(&base)).await.unwrap_err();
    assert_eq!(e.retry_after(), Some(Duration::from_secs(3600)));
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[cfg(feature = "reddit")]
#[tokio::test]
async fn fills_timeout_ms_from_client_timeout_and_keeps_explicit_one() {
    let body = r#"{"items":[{"title":"a"}],"nextCursor":null,"brandNew":1}"#;
    let (base, seen) = mock(vec![(200, vec![], body)]).await;
    let c = client(&base);
    let page = c
        .reddit()
        .search(fetchlayer::reddit::SearchRequest::new("q"))
        .await
        .unwrap();
    assert_eq!(page.items[0].title.as_deref(), Some("a"));
    assert_eq!(page.extra["brandNew"], 1, "unknown fields are kept");
    c.reddit()
        .search(fetchlayer::reddit::SearchRequest::new("q").timeout_ms(9_000))
        .await
        .unwrap();
    let seen = seen.lock().unwrap();
    let first: serde_json::Value = serde_json::from_str(&seen[0]).unwrap();
    let second: serde_json::Value = serde_json::from_str(&seen[1]).unwrap();
    assert_eq!(first["timeoutMs"], 25_000, "client timeout 30 s minus 5 s");
    assert_eq!(first["query"], "q");
    assert_eq!(second["timeoutMs"], 9_000);
}

#[cfg(feature = "reddit")]
#[tokio::test]
async fn page_stream_follows_after_cursor_and_stops() {
    use futures_util::TryStreamExt;
    let (base, seen) = mock(vec![
        (
            200,
            vec![],
            r#"{"items":[{"title":"a"}],"nextCursor":"c1"}"#,
        ),
        (
            200,
            vec![],
            r#"{"items":[{"title":"b"}],"nextCursor":"c2"}"#,
        ),
        (
            200,
            vec![],
            r#"{"items":[{"title":"c"}],"nextCursor":null}"#,
        ),
    ])
    .await;
    let c = client(&base);
    let titles: Vec<_> = c
        .reddit()
        .search_pages(fetchlayer::reddit::SearchRequest::new("q"))
        .items()
        .map_ok(|p| p.title.unwrap_or_default())
        .try_collect()
        .await
        .unwrap();
    assert_eq!(titles, ["a", "b", "c"]);
    let seen = seen.lock().unwrap();
    let afters: Vec<_> = seen
        .iter()
        .map(|b| serde_json::from_str::<serde_json::Value>(b).unwrap()["after"].clone())
        .collect();
    assert_eq!(afters, [serde_json::Value::Null, "c1".into(), "c2".into()]);
}
