//! Recent low-star Trustpilot reviews for a company.
//!
//! ```sh
//! FETCHLAYER_API_KEY=... cargo run --example trustpilot_reviews -- hellofresh.com
//! ```
use fetchlayer::trustpilot::CompanyReviewsRequest;

#[tokio::main]
async fn main() -> fetchlayer::Result<()> {
    let company = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "hellofresh.com".into());
    let client = fetchlayer::Client::from_env()?;

    let res = client
        .trustpilot()
        .company_reviews(
            CompanyReviewsRequest::new(company)
                .stars([1, 2])
                .language("en")
                .limit(20),
        )
        .await?;
    println!(
        "{} — TrustScore {:?}, {:?} reviews",
        res.display_name.as_deref().unwrap_or("?"),
        res.trust_score,
        res.total_review_count
    );
    for r in &res.reviews {
        println!(
            "{}★ {}  {}",
            r.rating.unwrap_or(0.0),
            r.published_at.as_deref().unwrap_or(""),
            r.title.as_deref().unwrap_or("")
        );
    }
    Ok(())
}
