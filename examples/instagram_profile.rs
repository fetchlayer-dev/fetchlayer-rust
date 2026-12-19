//! Read an Instagram profile.
//!
//! ```sh
//! FETCHLAYER_API_KEY=... cargo run --example instagram_profile -- nasa
//! ```
use fetchlayer::instagram::UserProfileRequest;

#[tokio::main]
async fn main() -> fetchlayer::Result<()> {
    let username = std::env::args().nth(1).unwrap_or_else(|| "nasa".into());
    let client = fetchlayer::Client::from_env()?;

    let res = client
        .instagram()
        .user_profile(UserProfileRequest::new().username(username))
        .await?;
    let Some(profile) = res.profile else {
        println!("no profile returned (restricted: {:?})", res.restricted);
        return Ok(());
    };
    let stats = profile.stats.unwrap_or_default();
    println!(
        "{} ({})\nfollowers: {:?}  following: {:?}  posts: {:?}\n{}",
        profile.username.unwrap_or_default(),
        profile.full_name.unwrap_or_default(),
        stats.follower_count,
        stats.following_count,
        stats.post_count,
        profile.biography.unwrap_or_default(),
    );
    Ok(())
}
