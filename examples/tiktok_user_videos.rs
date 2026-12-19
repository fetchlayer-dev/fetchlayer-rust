//! List a TikTok account's latest videos.
//!
//! ```sh
//! FETCHLAYER_API_KEY=... cargo run --example tiktok_user_videos -- nasa
//! ```
use fetchlayer::tiktok::UserVideosRequest;

#[tokio::main]
async fn main() -> fetchlayer::Result<()> {
    let username = std::env::args().nth(1).unwrap_or_else(|| "nasa".into());
    let client = fetchlayer::Client::from_env()?;

    let page = client
        .tiktok()
        .user_videos(
            UserVideosRequest::new()
                .username(username)
                .sort("latest")
                .limit(10),
        )
        .await?;

    for video in &page.videos {
        let plays = video
            .stats
            .as_ref()
            .and_then(|s| s.get("playCount"))
            .cloned();
        println!(
            "{}  plays={}  {}",
            video.created_at.as_deref().unwrap_or("?"),
            plays.unwrap_or_default(),
            video.description.as_deref().unwrap_or(""),
        );
    }
    println!("has more: {:?}", page.has_more);
    Ok(())
}
