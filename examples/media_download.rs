//! Download a file through a `/media` endpoint (here: an Instagram profile picture).
//!
//! ```sh
//! FETCHLAYER_API_KEY=... cargo run --example media_download -- nasa
//! ```
use fetchlayer::instagram::{MediaRequest, UserProfileRequest};

#[tokio::main]
async fn main() -> fetchlayer::Result<()> {
    let username = std::env::args().nth(1).unwrap_or_else(|| "nasa".into());
    let client = fetchlayer::Client::from_env()?;

    let res = client
        .instagram()
        .user_profile(UserProfileRequest::new().username(username.clone()))
        .await?;
    let Some(pic) = res.profile.and_then(|p| p.profile_pic_url) else {
        println!("no profile picture");
        return Ok(());
    };
    let media = client.instagram().media(MediaRequest::new(pic)).await?;
    let path = format!("{username}.jpg");
    std::fs::write(&path, &media.bytes).expect("write file");
    println!(
        "saved {} bytes ({:?}) to {path}",
        media.bytes.len(),
        media.content_type
    );
    Ok(())
}
