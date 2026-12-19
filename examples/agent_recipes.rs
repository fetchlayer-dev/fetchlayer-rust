//! The recipes from AGENTS.md, runnable. Each was run against the live API.
//!
//! ```sh
//! FETCHLAYER_API_KEY=... cargo run --example agent_recipes
//! ```
use futures_util::{StreamExt, TryStreamExt};

use fetchlayer::{Client, Error};

#[tokio::main]
async fn main() -> fetchlayer::Result<()> {
    let client = Client::from_env()?;
    top_by_score(&client).await?;
    post_with_comments(&client).await?;
    capped_pages(&client).await?;
    reddit_and_x(&client).await?;
    with_retry(&client).await?;
    Ok(())
}

// 1. Search a platform and keep the top N results by a numeric field.
async fn top_by_score(client: &Client) -> fetchlayer::Result<()> {
    use fetchlayer::reddit::SearchRequest;
    let page = client
        .reddit()
        .search(SearchRequest::new("rust web framework").limit(25))
        .await?;
    let mut posts = page.items;
    posts.sort_by(|a, b| b.score.unwrap_or(0.0).total_cmp(&a.score.unwrap_or(0.0)));
    for p in posts.iter().take(5) {
        println!(
            "{:>5} {}",
            p.score.unwrap_or(0.0),
            p.title.as_deref().unwrap_or("")
        );
    }
    Ok(())
}

// 2. Get one item in full: a Reddit post with its comments.
async fn post_with_comments(client: &Client) -> fetchlayer::Result<()> {
    use fetchlayer::reddit::{PostRequest, SearchRequest};
    let hit = client
        .reddit()
        .search(SearchRequest::new("tokio").limit(1))
        .await?;
    let Some(url) = hit.items.first().and_then(|p| p.permalink.clone()) else {
        return Ok(());
    };
    let post = client
        .reddit()
        .post(PostRequest::new(url).comment_limit(20))
        .await?;
    println!(
        "{} ({} comments)",
        post.title.unwrap_or_default(),
        post.comments.len()
    );
    for c in post.comments.iter().take(3) {
        println!(
            "  {}: {}",
            c.author.as_deref().unwrap_or("?"),
            c.body_text.as_deref().unwrap_or("").replace('\n', " ")
        );
    }
    Ok(())
}

// 3. Page through a list with a hard page cap.
async fn capped_pages(client: &Client) -> fetchlayer::Result<()> {
    use fetchlayer::youtube::CommentsRequest;
    let pages: Vec<_> = client
        .youtube()
        .comments_pages(CommentsRequest::new(
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        ))
        .take(2) // never more than 2 billed requests
        .try_collect()
        .await?;
    println!(
        "{} comments over {} pages",
        pages.iter().map(|p| p.comments.len()).sum::<usize>(),
        pages.len()
    );
    Ok(())
}

// 4. The same question on Reddit and X, merged into one list.
async fn reddit_and_x(client: &Client) -> fetchlayer::Result<()> {
    let q = "cursor ide";
    let (reddit, x) = tokio::join!(
        client
            .reddit()
            .search(fetchlayer::reddit::SearchRequest::new(q).limit(10)),
        client.twitter().search(
            fetchlayer::twitter::SearchRequest::new()
                .query(q)
                .product("Top")
                .count(10)
        ),
    );
    let mut merged: Vec<(&str, String)> = Vec::new();
    for p in reddit?.items {
        merged.push(("reddit", p.title.unwrap_or_default()));
    }
    for t in x?.tweets {
        merged.push(("x", t.text.unwrap_or_default()));
    }
    for (src, text) in merged.iter().take(10) {
        println!("[{src}] {}", text.replace('\n', " "));
    }
    Ok(())
}

// 5. Handle a retryable error with Retry-After (on top of the client's own retries).
async fn with_retry(client: &Client) -> fetchlayer::Result<()> {
    use fetchlayer::twitter::UserProfileDetailsRequest;
    for attempt in 0..3 {
        match client
            .twitter()
            .user_profile_details(UserProfileDetailsRequest::new("nasa"))
            .await
        {
            Ok(res) => {
                let profile = res.profile.unwrap_or_default();
                println!(
                    "{:?} has {:?} followers",
                    profile.name, profile.followers_count
                );
                return Ok(());
            }
            Err(Error::Api(e)) if e.retryable && attempt < 2 => {
                let wait = e.retry_after.unwrap_or(std::time::Duration::from_secs(2));
                eprintln!("{} (retryable), waiting {wait:?}", e.code);
                tokio::time::sleep(wait).await;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
