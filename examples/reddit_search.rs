//! Search Reddit and print the top posts.
//!
//! ```sh
//! FETCHLAYER_API_KEY=... cargo run --example reddit_search -- "rust async"
//! ```
use fetchlayer::reddit::SearchRequest;

#[tokio::main]
async fn main() -> fetchlayer::Result<()> {
    let query = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "rust async".into());
    let client = fetchlayer::Client::from_env()?;

    let page = client
        .reddit()
        .search(
            SearchRequest::new(query)
                .sort("top")
                .time("month")
                .limit(10),
        )
        .await?;

    for post in &page.items {
        println!(
            "{:>6} pts  {:>4} comments  r/{}  {}",
            post.score.unwrap_or(0.0),
            post.comment_count.unwrap_or(0.0),
            post.subreddit.as_deref().unwrap_or("?"),
            post.title.as_deref().unwrap_or(""),
        );
    }
    if let Some(cursor) = &page.next_cursor {
        println!("more: pass after = {cursor:?}");
    }
    Ok(())
}
