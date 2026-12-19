//! Search X/Twitter, follow two pages, then ask for completeness with partial results.
//!
//! ```sh
//! FETCHLAYER_API_KEY=... cargo run --example twitter_search -- "rustlang"
//! ```
use fetchlayer::twitter::SearchRequest;
use futures_util::{StreamExt, TryStreamExt};

#[tokio::main]
async fn main() -> fetchlayer::Result<()> {
    let query = std::env::args().nth(1).unwrap_or_else(|| "rustlang".into());
    let client = fetchlayer::Client::from_env()?;

    // Latest tweets, at most 2 pages (each page is one billed request).
    let pages: Vec<_> = client
        .twitter()
        .search_pages(
            SearchRequest::new()
                .query(query.clone())
                .product("Latest")
                .count(20),
        )
        .take(2)
        .try_collect()
        .await?;
    for tweet in pages.iter().flat_map(|p| &p.tweets) {
        let author = tweet
            .author
            .as_ref()
            .and_then(|a| a.handle.as_deref())
            .unwrap_or("?");
        let likes = tweet.counts.as_ref().and_then(|c| c.likes).unwrap_or(0);
        println!(
            "@{author} ({likes} likes): {}",
            tweet.text.as_deref().unwrap_or("").replace('\n', " ")
        );
    }

    // A fuller result set: with partialResults, whatever is ready within
    // timeoutMs comes back now (partial = true), and the stream keeps following
    // nextCursor for the rest.
    let req = SearchRequest::new()
        .query(query)
        .product("Top")
        .prioritize("completeness")
        .partial_results(true)
        .timeout_ms(30_000);
    let mut pages = client.twitter().search_pages(req).take(3);
    while let Some(page) = pages.next().await {
        let page = page?;
        println!(
            "page: {} tweets, partial = {:?}",
            page.tweets.len(),
            page.partial
        );
    }
    Ok(())
}
