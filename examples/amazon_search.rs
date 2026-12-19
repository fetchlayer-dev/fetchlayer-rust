//! Search Amazon under a price cap.
//!
//! ```sh
//! FETCHLAYER_API_KEY=... cargo run --example amazon_search -- "mechanical keyboard"
//! ```
use fetchlayer::amazon::SearchProductsRequest;

#[tokio::main]
async fn main() -> fetchlayer::Result<()> {
    let query = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "mechanical keyboard".into());
    let client = fetchlayer::Client::from_env()?;

    let res = client
        .amazon()
        .search_products(
            SearchProductsRequest::new(query)
                .marketplace("com")
                .max_price(100.0),
        )
        .await?;
    for p in &res.products {
        // price is {amount, currency, display}; rating is {average, count}.
        let price = p
            .price
            .as_ref()
            .and_then(|v| v["display"].as_str())
            .unwrap_or("-");
        let stars = p.rating.as_ref().and_then(|v| v["average"].as_f64());
        println!(
            "{}  {:>9}  {:?}★  {}",
            p.asin.as_deref().unwrap_or("?"),
            price,
            stars,
            p.title.as_deref().unwrap_or(""),
        );
    }
    Ok(())
}
