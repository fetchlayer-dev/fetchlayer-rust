//! Stream a YouTube video's top comments, capped at 50.
//!
//! ```sh
//! FETCHLAYER_API_KEY=... cargo run --example youtube_comments -- https://www.youtube.com/watch?v=dQw4w9WgXcQ
//! ```
use fetchlayer::youtube::CommentsRequest;
use futures_util::{StreamExt, TryStreamExt};

#[tokio::main]
async fn main() -> fetchlayer::Result<()> {
    let url = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "https://www.youtube.com/watch?v=dQw4w9WgXcQ".into());
    let client = fetchlayer::Client::from_env()?;

    // `.items()` fetches pages lazily, so `take(50)` bills only the pages it needs.
    let comments: Vec<_> = client
        .youtube()
        .comments_pages(CommentsRequest::new(url).sort("top"))
        .items()
        .take(50)
        .try_collect()
        .await?;

    for c in &comments {
        println!(
            "{:>7} likes  {}: {}",
            c.likes.unwrap_or(0.0),
            c.username.as_deref().unwrap_or("?"),
            c.comment.as_deref().unwrap_or("").replace('\n', " "),
        );
    }
    Ok(())
}
