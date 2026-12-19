//! Google results for a query, with the AI overview when Google shows one.
//!
//! ```sh
//! FETCHLAYER_API_KEY=... cargo run --example google_search -- "open source crm"
//! ```
use fetchlayer::google_search::SearchRequest;

#[tokio::main]
async fn main() -> fetchlayer::Result<()> {
    let query = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "open source crm".into());
    let client = fetchlayer::Client::from_env()?;

    let res = client
        .google_search()
        .search(SearchRequest::new(query).limit(10))
        .await?;
    for r in &res.organic_results {
        println!(
            "{:>2}. {}  {}",
            r.position.unwrap_or_default(),
            r.title.as_deref().unwrap_or(""),
            r.url.as_deref().unwrap_or(""),
        );
    }
    for q in &res.people_also_ask {
        println!("people also ask: {q}");
    }
    if let Some(ai) = res.ai_overview.as_ref().and_then(|a| a.text.as_deref()) {
        println!(
            "\nAI overview: {}",
            ai.chars().take(300).collect::<String>()
        );
    }
    Ok(())
}
