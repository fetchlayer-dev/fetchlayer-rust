//! The README's code, compiled (not run) so the README cannot drift from the API.
#![allow(dead_code, unused_variables, clippy::all)]

use std::time::Duration;

use fetchlayer::{Error, ErrorCode, RetryPolicy};
use futures_util::{StreamExt, TryStreamExt};

async fn quick_start() -> fetchlayer::Result<()> {
    let client = fetchlayer::Client::from_env()?; // reads FETCHLAYER_API_KEY
    let req = fetchlayer::reddit::SearchRequest::new("rust async")
        .sort("top")
        .limit(10);
    let page = client.reddit().search(req).await?;
    for post in &page.items {
        println!("{:?} {:?}", post.score, post.title);
    }
    Ok(())
}

async fn auth() -> fetchlayer::Result<()> {
    let client = fetchlayer::Client::builder()
        .api_key(std::env::var("FETCHLAYER_API_KEY").unwrap())
        .timeout(Duration::from_secs(60))
        .max_retries(3)
        .build()?;
    Ok(())
}

async fn how_it_works(client: fetchlayer::Client) -> fetchlayer::Result<()> {
    use fetchlayer::twitter::UserTweetsRequest;

    let res = client
        .twitter()
        .user_tweets(UserTweetsRequest::new("nasa").count(20))
        .await?;
    for t in &res.tweets {
        let likes = t.counts.as_ref().and_then(|c| c.likes);
        println!("{likes:?} {}", t.text.as_deref().unwrap_or(""));
    }
    Ok(())
}

async fn pagination(client: fetchlayer::Client) -> fetchlayer::Result<()> {
    use fetchlayer::youtube::CommentsRequest;

    let pages: Vec<_> = client
        .youtube()
        .comments_pages(CommentsRequest::new(
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        ))
        .take(3)
        .try_collect()
        .await?;
    let comments: Vec<_> = client
        .youtube()
        .comments_pages(CommentsRequest::new(
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        ))
        .items()
        .take(50)
        .try_collect()
        .await?;
    let req = fetchlayer::twitter::SearchRequest::new()
        .query("x")
        .prioritize("completeness")
        .partial_results(true);
    let _ = client.twitter().search_pages(req);
    Ok(())
}

async fn errors(client: fetchlayer::Client, url: String) -> fetchlayer::Result<()> {
    match client
        .reddit()
        .post(fetchlayer::reddit::PostRequest::new(url))
        .await
    {
        Ok(post) => println!("{:?}", post.title),
        Err(e) if e.code() == Some(&ErrorCode::NotFound) => println!("gone"),
        Err(e) if e.code() == Some(&ErrorCode::InsufficientCredits) => println!("top up"),
        Err(Error::Api(api)) if api.retryable => println!("try again in {:?}", api.retry_after),
        Err(e) => return Err(e),
    }
    let client = fetchlayer::Client::builder_from_env()
        .retry_policy(
            RetryPolicy::default()
                .max_retries(5)
                .max_wait(Duration::from_secs(30)),
        )
        .build()?;
    let _ = RetryPolicy::default().retry_connect_errors(true);
    Ok(())
}

#[cfg(feature = "blocking")]
fn blocking() -> fetchlayer::Result<()> {
    let client = fetchlayer::blocking::Client::from_env()?;
    let res = client
        .google_search()
        .search(fetchlayer::google_search::SearchRequest::new(
            "rust web framework",
        ))?;
    let posts: Vec<_> = client
        .reddit()
        .search_pages(fetchlayer::reddit::SearchRequest::new("axum"))
        .items()
        .take(40)
        .collect::<Result<_, _>>()?;
    Ok(())
}

async fn anything_else(client: fetchlayer::Client) -> fetchlayer::Result<()> {
    let credits: f64 = client.credits().await?;
    let raw = client
        .post_raw(
            "reddit/search",
            &fetchlayer::serde_json::json!({"query": "tokio"}),
        )
        .await?;
    let _ = fetchlayer::Client::builder().http_client(reqwest::Client::new());
    let m: Option<fetchlayer::Media> = None;
    Ok(())
}

#[test]
fn readme_compiles() {}
