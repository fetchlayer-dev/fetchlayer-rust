//! Handling errors: codes, retryable flags, Retry-After, and the raw escape hatch.
//!
//! ```sh
//! FETCHLAYER_API_KEY=... cargo run --example errors
//! ```
use std::time::Duration;

use fetchlayer::{Client, Error, ErrorCode, RetryPolicy};

#[tokio::main]
async fn main() -> fetchlayer::Result<()> {
    let client = Client::builder_from_env()
        .timeout(Duration::from_secs(60))
        .retry_policy(
            RetryPolicy::default()
                .max_retries(3)
                .max_wait(Duration::from_secs(30)),
        )
        .build()?;

    println!("credits left: {}", client.credits().await?);

    // A post that does not exist: a typed 404.
    let req =
        fetchlayer::reddit::PostRequest::new("https://www.reddit.com/r/rust/comments/zzzzzzz/x/");
    match client.reddit().post(req).await {
        Ok(post) => println!("found: {:?}", post.title),
        Err(e) if e.code() == Some(&ErrorCode::NotFound) => {
            println!("not found (request id {:?})", e.request_id())
        }
        Err(e) if e.code() == Some(&ErrorCode::InsufficientCredits) => {
            println!("out of credits: https://fetchlayer.dev/pricing")
        }
        Err(Error::Api(api)) if api.retryable => {
            println!("retryable {}; wait {:?}", api.code, api.retry_after)
        }
        Err(e) => println!("other error: {e}"),
    }

    // Any endpoint, untyped (for one newer than this SDK).
    let raw = client
        .post_raw(
            "reddit/search",
            &fetchlayer::serde_json::json!({ "query": "tokio", "limit": 3 }),
        )
        .await?;
    println!("raw: {} items", raw["items"].as_array().map_or(0, Vec::len));
    Ok(())
}
