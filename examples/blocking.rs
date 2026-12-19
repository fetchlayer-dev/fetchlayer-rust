//! The blocking client (feature `blocking`): no async runtime needed.
//!
//! ```sh
//! FETCHLAYER_API_KEY=... cargo run --example blocking --features blocking
//! ```
use fetchlayer::google_search::SearchRequest;

fn main() -> fetchlayer::Result<()> {
    let client = fetchlayer::blocking::Client::from_env()?;
    let res = client
        .google_search()
        .search(SearchRequest::new("rust web framework").limit(5))?;
    for r in &res.organic_results {
        println!("{}", r.url.as_deref().unwrap_or(""));
    }
    // Pages are an iterator; cap them.
    let posts: Vec<_> = client
        .reddit()
        .search_pages(fetchlayer::reddit::SearchRequest::new("axum").limit(25))
        .items()
        .take(40)
        .collect::<Result<_, _>>()?;
    println!("{} reddit posts", posts.len());
    Ok(())
}
