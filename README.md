# FetchLayer Rust SDK

<p align="center">
<a href="https://fetchlayer.dev/documentation/integrations/ai-agents#sdk-rust">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/fetchlayer-dev/fetchlayer-rust/main/assets/banner-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/fetchlayer-dev/fetchlayer-rust/main/assets/banner-light.svg">
  <img alt="FetchLayer for Rust: official SDK for 41 platforms" src="https://raw.githubusercontent.com/fetchlayer-dev/fetchlayer-rust/main/assets/banner.png" width="100%">
</picture>
</a>
</p>

<p align="center">
<a href="https://fetchlayer.dev/"><picture><source media="(prefers-color-scheme: light)" srcset="https://fetchlayer.dev/api/badge/tile/requests.svg?theme=light"><img alt="FetchLayer Requests today (live)" src="https://fetchlayer.dev/api/badge/tile/requests.svg?theme=dark" width="200"></picture></a>&nbsp;
<a href="https://status.fetchlayer.dev/"><picture><source media="(prefers-color-scheme: light)" srcset="https://fetchlayer.dev/api/badge/tile/uptime.svg?theme=light"><img alt="FetchLayer Uptime, 30 days (live)" src="https://fetchlayer.dev/api/badge/tile/uptime.svg?theme=dark" width="200"></picture></a>&nbsp;
<a href="https://fetchlayer.dev/mcp"><picture><source media="(prefers-color-scheme: light)" srcset="https://fetchlayer.dev/api/badge/tile/mcp-tools.svg?theme=light"><img alt="FetchLayer MCP tools (live)" src="https://fetchlayer.dev/api/badge/tile/mcp-tools.svg?theme=dark" width="200"></picture></a>&nbsp;
<a href="https://fetchlayer.dev/documentation"><picture><source media="(prefers-color-scheme: light)" srcset="https://fetchlayer.dev/api/badge/tile/platforms.svg?theme=light"><img alt="FetchLayer Platforms (live)" src="https://fetchlayer.dev/api/badge/tile/platforms.svg?theme=dark" width="200"></picture></a>
</p>

<p align="center">
<a href="https://crates.io/crates/fetchlayer"><img alt="crates.io" src="https://img.shields.io/crates/v/fetchlayer.svg"></a>&nbsp;
<a href="https://github.com/fetchlayer-dev/fetchlayer-rust/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/fetchlayer-dev/fetchlayer-rust/actions/workflows/ci.yml/badge.svg"></a>&nbsp;
<a href="https://github.com/fetchlayer-dev/fetchlayer-rust/blob/main/LICENSE"><img alt="license: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg"></a>&nbsp;
<a href="https://fetchlayer.dev/documentation"><img alt="docs" src="https://img.shields.io/badge/docs-fetchlayer.dev-111"></a>&nbsp;
<a href="https://docs.rs/fetchlayer"><img alt="docs.rs" src="https://img.shields.io/docsrs/fetchlayer"></a>
</p>

The official Rust SDK for [FetchLayer](https://fetchlayer.dev/), the public-data API for 41 platforms: Reddit, X/Twitter, TikTok, Instagram, YouTube, Threads, Bluesky, app stores, ad libraries, review sites, Shopify, Amazon, eBay, Google, Bing and DuckDuckGo search, and more. Every endpoint is a typed async method, and every response is a typed struct. FetchLayer is also available to AI agents as an [MCP server](https://fetchlayer.dev/mcp).

> **Open-source SDK, hosted API.** The crate is MIT-licensed. Calls need a free [FetchLayer API key](https://fetchlayer.dev/signin): 30 free requests, no card. After that you pay per request.

## Quick start

**Use it from your AI agent (no code):**

```bash
npx fetchlayer
```

This finds Claude Code, Codex, Cursor, VS Code, Antigravity, OpenCode and Hermes on your machine, signs you up free and adds the FetchLayer MCP server to each one.

**Use it from code:**

```rust
let client = fetchlayer::Client::from_env()?; // reads FETCHLAYER_API_KEY
let req = fetchlayer::reddit::SearchRequest::new("rust async").sort("top").limit(10);
let page = client.reddit().search(req).await?;
for post in &page.items { println!("{:?} {:?}", post.score, post.title); }
```

## Install

```bash
cargo add fetchlayer
cargo add tokio --features full
```

Needs Rust 1.88 or newer. TLS is rustls by default (`native-tls` is available as a feature).

## Get an API key

1. Sign in at [fetchlayer.dev/signin](https://fetchlayer.dev/signin). You get 30 free requests, and no card is needed.
2. Copy the key from the dashboard. It starts with `ss-`.
3. Put it in the environment: `export FETCHLAYER_API_KEY=ss-...`

## Auth

`Client::from_env()` reads `FETCHLAYER_API_KEY` (and an optional `FETCHLAYER_BASE_URL`). Alternatively, pass the key yourself:

```rust
use std::time::Duration;

let client = fetchlayer::Client::builder()
    .api_key(std::env::var("FETCHLAYER_API_KEY").unwrap())
    .timeout(Duration::from_secs(60))
    .max_retries(3)
    .build()?;
```

The SDK sends `Authorization: Bearer <key>` to `https://api.fetchlayer.dev`. The key is redacted from `Debug` output and marked sensitive in headers.

## How it works

- `client.<platform>()` returns that platform's endpoints: `client.reddit()`, `client.twitter()`, `client.google_maps()` and so on.
- Each endpoint is one method that takes a request struct: `client.twitter().user_tweets(UserTweetsRequest::new("nasa"))`. Method names follow the endpoint path (`/twitter/user-tweets` → `user_tweets`).
- Request structs live in `fetchlayer::<platform>`. Pass the required parameters to `new(...)` and set optional ones with setters named after the parameter (`.limit(10)`, `.sort("new")`, `.timeout_ms(30_000)`).
- Response fields are the API's camelCase names in snake_case. They are `Option<T>` (or `Vec<T>` for lists), because any field can be absent or `null`.
- **Forward-compatible:** fields the SDK doesn't know yet are kept in each struct's `extra` map. A field whose JSON type drifts (say `"42"` for `42`) is coerced, or left empty, instead of failing the call.

```rust
use fetchlayer::twitter::UserTweetsRequest;

let res = client.twitter().user_tweets(UserTweetsRequest::new("nasa").count(20)).await?;
for t in &res.tweets {
    let likes = t.counts.as_ref().and_then(|c| c.likes);
    println!("{likes:?} {}", t.text.as_deref().unwrap_or(""));
}
```

## Platforms and endpoints

Every platform below is one module and one `Client` method. Each link goes to that endpoint's documentation on fetchlayer.dev.

<!-- endpoints:start -->
| Platform | Client method | Endpoints |
| --- | --- | --- |
| [Reddit](https://fetchlayer.dev/documentation/reddit) | `client.reddit()` | [`search`](https://fetchlayer.dev/documentation/reddit/endpoints/search) · [`search_comments`](https://fetchlayer.dev/documentation/reddit/endpoints/search-comments) · [`post`](https://fetchlayer.dev/documentation/reddit/endpoints/post) · [`more_comments`](https://fetchlayer.dev/documentation/reddit/endpoints/more-comments) · [`community_posts`](https://fetchlayer.dev/documentation/reddit/endpoints/community-posts) · [`domain_posts`](https://fetchlayer.dev/documentation/reddit/endpoints/domain-posts) · [`community_details`](https://fetchlayer.dev/documentation/reddit/endpoints/community-details) · [`user_profile`](https://fetchlayer.dev/documentation/reddit/endpoints/user-profile) · [`user_posts`](https://fetchlayer.dev/documentation/reddit/endpoints/user-posts) · [`user_comments`](https://fetchlayer.dev/documentation/reddit/endpoints/user-comments) · [`community_comments`](https://fetchlayer.dev/documentation/reddit/endpoints/community-comments) · [`search_communities`](https://fetchlayer.dev/documentation/reddit/endpoints/search-communities) · [`search_users`](https://fetchlayer.dev/documentation/reddit/endpoints/search-users) · [`comment_permalink`](https://fetchlayer.dev/documentation/reddit/endpoints/comment-permalink) · [`popular`](https://fetchlayer.dev/documentation/reddit/endpoints/popular) · [`leaderboard`](https://fetchlayer.dev/documentation/reddit/endpoints/leaderboard) · [`resolve_url_type`](https://fetchlayer.dev/documentation/reddit/endpoints/resolve-url-type) · [`explore`](https://fetchlayer.dev/documentation/reddit/endpoints/explore) |
| [X / Twitter](https://fetchlayer.dev/documentation/twitter) | `client.twitter()` | [`search`](https://fetchlayer.dev/documentation/twitter/endpoints/search) · [`tweet_detail`](https://fetchlayer.dev/documentation/twitter/endpoints/tweet-detail) · [`tweet_replies`](https://fetchlayer.dev/documentation/twitter/endpoints/tweet-replies) · [`tweet_quotes`](https://fetchlayer.dev/documentation/twitter/endpoints/tweet-quotes) · [`tweet_thread`](https://fetchlayer.dev/documentation/twitter/endpoints/tweet-thread) · [`video_transcript`](https://fetchlayer.dev/documentation/twitter/endpoints/video-transcript) · [`user_profile_details`](https://fetchlayer.dev/documentation/twitter/endpoints/user-profile-details) · [`about_profile`](https://fetchlayer.dev/documentation/twitter/endpoints/about-profile) · [`user_tweets`](https://fetchlayer.dev/documentation/twitter/endpoints/user-tweets) · [`user_replies`](https://fetchlayer.dev/documentation/twitter/endpoints/user-replies) · [`following`](https://fetchlayer.dev/documentation/twitter/endpoints/following) · [`followers`](https://fetchlayer.dev/documentation/twitter/endpoints/followers) · [`verified_followers`](https://fetchlayer.dev/documentation/twitter/endpoints/verified-followers) |
| [TikTok](https://fetchlayer.dev/documentation/tiktok) | `client.tiktok()` | [`user_profile`](https://fetchlayer.dev/documentation/tiktok/endpoints/user-profile) · [`user_videos`](https://fetchlayer.dev/documentation/tiktok/endpoints/user-videos) · [`video_detail`](https://fetchlayer.dev/documentation/tiktok/endpoints/video-detail) · [`comments`](https://fetchlayer.dev/documentation/tiktok/endpoints/comments) · [`video_transcript`](https://fetchlayer.dev/documentation/tiktok/endpoints/video-transcript) · [`search_videos`](https://fetchlayer.dev/documentation/tiktok/endpoints/search-videos) · [`hashtag_videos`](https://fetchlayer.dev/documentation/tiktok/endpoints/hashtag-videos) · [`resolve_url`](https://fetchlayer.dev/documentation/tiktok/endpoints/resolve-url) · [`media`](https://fetchlayer.dev/documentation/tiktok/endpoints/media) |
| [Instagram](https://fetchlayer.dev/documentation/instagram) | `client.instagram()` | [`user_profile`](https://fetchlayer.dev/documentation/instagram/endpoints/user-profile) · [`user_posts`](https://fetchlayer.dev/documentation/instagram/endpoints/user-posts) · [`hashtag_posts`](https://fetchlayer.dev/documentation/instagram/endpoints/hashtag-posts) · [`tagged_posts`](https://fetchlayer.dev/documentation/instagram/endpoints/tagged-posts) · [`user_reels`](https://fetchlayer.dev/documentation/instagram/endpoints/user-reels) · [`trial_reels`](https://fetchlayer.dev/documentation/instagram/endpoints/trial-reels) · [`user_stories`](https://fetchlayer.dev/documentation/instagram/endpoints/user-stories) · [`post_detail`](https://fetchlayer.dev/documentation/instagram/endpoints/post-detail) · [`post_comments`](https://fetchlayer.dev/documentation/instagram/endpoints/post-comments) · [`comment_replies`](https://fetchlayer.dev/documentation/instagram/endpoints/comment-replies) · [`reels_feed`](https://fetchlayer.dev/documentation/instagram/endpoints/reels-feed) · [`reels_search`](https://fetchlayer.dev/documentation/instagram/endpoints/reels-search) · [`trending_searches`](https://fetchlayer.dev/documentation/instagram/endpoints/trending-searches) · [`resolve_url`](https://fetchlayer.dev/documentation/instagram/endpoints/resolve-url) · [`media`](https://fetchlayer.dev/documentation/instagram/endpoints/media) |
| [YouTube](https://fetchlayer.dev/documentation/youtube) | `client.youtube()` | [`comments`](https://fetchlayer.dev/documentation/youtube/endpoints/comments) · [`transcript`](https://fetchlayer.dev/documentation/youtube/endpoints/transcript) · [`replies`](https://fetchlayer.dev/documentation/youtube/endpoints/replies) · [`search`](https://fetchlayer.dev/documentation/youtube/endpoints/search) · [`video`](https://fetchlayer.dev/documentation/youtube/endpoints/video) · [`channel`](https://fetchlayer.dev/documentation/youtube/endpoints/channel) |
| [Threads](https://fetchlayer.dev/documentation/threads) | `client.threads()` | [`post_detail`](https://fetchlayer.dev/documentation/threads/endpoints/post-detail) · [`post_replies`](https://fetchlayer.dev/documentation/threads/endpoints/post-replies) · [`user_profile`](https://fetchlayer.dev/documentation/threads/endpoints/user-profile) · [`user_threads`](https://fetchlayer.dev/documentation/threads/endpoints/user-threads) · [`search_posts`](https://fetchlayer.dev/documentation/threads/endpoints/search-posts) · [`search_users`](https://fetchlayer.dev/documentation/threads/endpoints/search-users) · [`topic_posts`](https://fetchlayer.dev/documentation/threads/endpoints/topic-posts) · [`trending_topics`](https://fetchlayer.dev/documentation/threads/endpoints/trending-topics) · [`resolve_url`](https://fetchlayer.dev/documentation/threads/endpoints/resolve-url) · [`media`](https://fetchlayer.dev/documentation/threads/endpoints/media) |
| [Bluesky](https://fetchlayer.dev/documentation/bluesky) | `client.bluesky()` | [`post_detail`](https://fetchlayer.dev/documentation/bluesky/endpoints/post-detail) · [`post_replies`](https://fetchlayer.dev/documentation/bluesky/endpoints/post-replies) · [`post_quotes`](https://fetchlayer.dev/documentation/bluesky/endpoints/post-quotes) · [`post_likes`](https://fetchlayer.dev/documentation/bluesky/endpoints/post-likes) · [`post_reposts`](https://fetchlayer.dev/documentation/bluesky/endpoints/post-reposts) · [`user_profile`](https://fetchlayer.dev/documentation/bluesky/endpoints/user-profile) · [`user_posts`](https://fetchlayer.dev/documentation/bluesky/endpoints/user-posts) · [`user_likes`](https://fetchlayer.dev/documentation/bluesky/endpoints/user-likes) · [`user_followers`](https://fetchlayer.dev/documentation/bluesky/endpoints/user-followers) · [`user_following`](https://fetchlayer.dev/documentation/bluesky/endpoints/user-following) · [`search_posts`](https://fetchlayer.dev/documentation/bluesky/endpoints/search-posts) · [`hashtag_posts`](https://fetchlayer.dev/documentation/bluesky/endpoints/hashtag-posts) · [`search_users`](https://fetchlayer.dev/documentation/bluesky/endpoints/search-users) · [`trending_topics`](https://fetchlayer.dev/documentation/bluesky/endpoints/trending-topics) · [`topic_posts`](https://fetchlayer.dev/documentation/bluesky/endpoints/topic-posts) · [`feed_posts`](https://fetchlayer.dev/documentation/bluesky/endpoints/feed-posts) · [`feed_detail`](https://fetchlayer.dev/documentation/bluesky/endpoints/feed-detail) · [`list_detail`](https://fetchlayer.dev/documentation/bluesky/endpoints/list-detail) · [`list_posts`](https://fetchlayer.dev/documentation/bluesky/endpoints/list-posts) · [`starter_pack`](https://fetchlayer.dev/documentation/bluesky/endpoints/starter-pack) · [`resolve_url`](https://fetchlayer.dev/documentation/bluesky/endpoints/resolve-url) · [`media`](https://fetchlayer.dev/documentation/bluesky/endpoints/media) |
| [Weibo](https://fetchlayer.dev/documentation/weibo) | `client.weibo()` | [`post_detail`](https://fetchlayer.dev/documentation/weibo/endpoints/post-detail) · [`post_comments`](https://fetchlayer.dev/documentation/weibo/endpoints/post-comments) · [`comment_replies`](https://fetchlayer.dev/documentation/weibo/endpoints/comment-replies) · [`user_profile`](https://fetchlayer.dev/documentation/weibo/endpoints/user-profile) · [`user_posts`](https://fetchlayer.dev/documentation/weibo/endpoints/user-posts) · [`search_posts`](https://fetchlayer.dev/documentation/weibo/endpoints/search-posts) · [`search_users`](https://fetchlayer.dev/documentation/weibo/endpoints/search-users) · [`trending`](https://fetchlayer.dev/documentation/weibo/endpoints/trending) · [`resolve_url`](https://fetchlayer.dev/documentation/weibo/endpoints/resolve-url) · [`media`](https://fetchlayer.dev/documentation/weibo/endpoints/media) |
| [Douyin](https://fetchlayer.dev/documentation/douyin) | `client.douyin()` | [`video_detail`](https://fetchlayer.dev/documentation/douyin/endpoints/video-detail) · [`video_comments`](https://fetchlayer.dev/documentation/douyin/endpoints/video-comments) · [`comment_replies`](https://fetchlayer.dev/documentation/douyin/endpoints/comment-replies) · [`related_videos`](https://fetchlayer.dev/documentation/douyin/endpoints/related-videos) · [`collection_videos`](https://fetchlayer.dev/documentation/douyin/endpoints/collection-videos) · [`user_profile`](https://fetchlayer.dev/documentation/douyin/endpoints/user-profile) · [`user_videos`](https://fetchlayer.dev/documentation/douyin/endpoints/user-videos) · [`trending`](https://fetchlayer.dev/documentation/douyin/endpoints/trending) · [`hashtag_detail`](https://fetchlayer.dev/documentation/douyin/endpoints/hashtag-detail) · [`resolve_url`](https://fetchlayer.dev/documentation/douyin/endpoints/resolve-url) |
| [Link in Bio](https://fetchlayer.dev/documentation/link-in-bio) | `client.link_in_bio()` | [`profile`](https://fetchlayer.dev/documentation/link-in-bio/endpoints/profile) · [`links`](https://fetchlayer.dev/documentation/link-in-bio/endpoints/links) · [`unwrap_link`](https://fetchlayer.dev/documentation/link-in-bio/endpoints/unwrap-link) · [`detect_provider`](https://fetchlayer.dev/documentation/link-in-bio/endpoints/detect-provider) · [`resolve_url`](https://fetchlayer.dev/documentation/link-in-bio/endpoints/resolve-url) |
| [Apple App Store](https://fetchlayer.dev/documentation/appstore) | `client.appstore()` | [`search`](https://fetchlayer.dev/documentation/appstore/endpoints/search) · [`reviews`](https://fetchlayer.dev/documentation/appstore/endpoints/reviews) |
| [Google Play Store](https://fetchlayer.dev/documentation/playstore) | `client.playstore()` | [`search`](https://fetchlayer.dev/documentation/playstore/endpoints/search) · [`reviews`](https://fetchlayer.dev/documentation/playstore/endpoints/reviews) |
| [Facebook Ad Library](https://fetchlayer.dev/documentation/facebook-ad-library) | `client.facebook_ad_library()` | [`search_ads`](https://fetchlayer.dev/documentation/facebook-ad-library/endpoints/search-ads) · [`advertiser_ads`](https://fetchlayer.dev/documentation/facebook-ad-library/endpoints/advertiser-ads) · [`search_advertisers`](https://fetchlayer.dev/documentation/facebook-ad-library/endpoints/search-advertisers) · [`advertiser_profile`](https://fetchlayer.dev/documentation/facebook-ad-library/endpoints/advertiser-profile) · [`ad_detail`](https://fetchlayer.dev/documentation/facebook-ad-library/endpoints/ad-detail) · [`ad_media`](https://fetchlayer.dev/documentation/facebook-ad-library/endpoints/ad-media) · [`media`](https://fetchlayer.dev/documentation/facebook-ad-library/endpoints/media) · [`resolve_url`](https://fetchlayer.dev/documentation/facebook-ad-library/endpoints/resolve-url) |
| [Google Ad Library](https://fetchlayer.dev/documentation/google-ad-library) | `client.google_ad_library()` | [`search_ads`](https://fetchlayer.dev/documentation/google-ad-library/endpoints/search-ads) · [`advertiser_ads`](https://fetchlayer.dev/documentation/google-ad-library/endpoints/advertiser-ads) · [`search_advertisers`](https://fetchlayer.dev/documentation/google-ad-library/endpoints/search-advertisers) · [`advertiser_profile`](https://fetchlayer.dev/documentation/google-ad-library/endpoints/advertiser-profile) · [`ad_detail`](https://fetchlayer.dev/documentation/google-ad-library/endpoints/ad-detail) · [`ad_media`](https://fetchlayer.dev/documentation/google-ad-library/endpoints/ad-media) · [`media`](https://fetchlayer.dev/documentation/google-ad-library/endpoints/media) · [`resolve_url`](https://fetchlayer.dev/documentation/google-ad-library/endpoints/resolve-url) |
| [LinkedIn Ad Library](https://fetchlayer.dev/documentation/linkedin-ad-library) | `client.linkedin_ad_library()` | [`search_ads`](https://fetchlayer.dev/documentation/linkedin-ad-library/endpoints/search-ads) · [`advertiser_ads`](https://fetchlayer.dev/documentation/linkedin-ad-library/endpoints/advertiser-ads) · [`search_advertisers`](https://fetchlayer.dev/documentation/linkedin-ad-library/endpoints/search-advertisers) · [`ad_detail`](https://fetchlayer.dev/documentation/linkedin-ad-library/endpoints/ad-detail) · [`ad_media`](https://fetchlayer.dev/documentation/linkedin-ad-library/endpoints/ad-media) · [`media`](https://fetchlayer.dev/documentation/linkedin-ad-library/endpoints/media) · [`resolve_url`](https://fetchlayer.dev/documentation/linkedin-ad-library/endpoints/resolve-url) |
| [TikTok Ad Library](https://fetchlayer.dev/documentation/tiktok-ad-library) | `client.tiktok_ad_library()` | [`search_ads`](https://fetchlayer.dev/documentation/tiktok-ad-library/endpoints/search-ads) · [`advertiser_ads`](https://fetchlayer.dev/documentation/tiktok-ad-library/endpoints/advertiser-ads) · [`search_advertisers`](https://fetchlayer.dev/documentation/tiktok-ad-library/endpoints/search-advertisers) · [`advertiser_profile`](https://fetchlayer.dev/documentation/tiktok-ad-library/endpoints/advertiser-profile) · [`ad_detail`](https://fetchlayer.dev/documentation/tiktok-ad-library/endpoints/ad-detail) · [`ad_media`](https://fetchlayer.dev/documentation/tiktok-ad-library/endpoints/ad-media) · [`media`](https://fetchlayer.dev/documentation/tiktok-ad-library/endpoints/media) · [`resolve_url`](https://fetchlayer.dev/documentation/tiktok-ad-library/endpoints/resolve-url) |
| [Trustpilot](https://fetchlayer.dev/documentation/trustpilot) | `client.trustpilot()` | [`search_companies`](https://fetchlayer.dev/documentation/trustpilot/endpoints/search-companies) · [`company_profile`](https://fetchlayer.dev/documentation/trustpilot/endpoints/company-profile) · [`company_reviews`](https://fetchlayer.dev/documentation/trustpilot/endpoints/company-reviews) · [`review`](https://fetchlayer.dev/documentation/trustpilot/endpoints/review) · [`resolve_url`](https://fetchlayer.dev/documentation/trustpilot/endpoints/resolve-url) |
| [Tripadvisor](https://fetchlayer.dev/documentation/tripadvisor) | `client.tripadvisor()` | [`search_locations`](https://fetchlayer.dev/documentation/tripadvisor/endpoints/search-locations) · [`location_profile`](https://fetchlayer.dev/documentation/tripadvisor/endpoints/location-profile) · [`location_reviews`](https://fetchlayer.dev/documentation/tripadvisor/endpoints/location-reviews) · [`location_photos`](https://fetchlayer.dev/documentation/tripadvisor/endpoints/location-photos) · [`media`](https://fetchlayer.dev/documentation/tripadvisor/endpoints/media) · [`resolve_url`](https://fetchlayer.dev/documentation/tripadvisor/endpoints/resolve-url) |
| [Glassdoor](https://fetchlayer.dev/documentation/glassdoor) | `client.glassdoor()` | [`search_companies`](https://fetchlayer.dev/documentation/glassdoor/endpoints/search-companies) · [`company_profile`](https://fetchlayer.dev/documentation/glassdoor/endpoints/company-profile) · [`company_reviews`](https://fetchlayer.dev/documentation/glassdoor/endpoints/company-reviews) · [`company_salaries`](https://fetchlayer.dev/documentation/glassdoor/endpoints/company-salaries) · [`interview_reports`](https://fetchlayer.dev/documentation/glassdoor/endpoints/interview-reports) · [`resolve_url`](https://fetchlayer.dev/documentation/glassdoor/endpoints/resolve-url) |
| [Goodreads](https://fetchlayer.dev/documentation/goodreads) | `client.goodreads()` | [`book_detail`](https://fetchlayer.dev/documentation/goodreads/endpoints/book-detail) · [`book_reviews`](https://fetchlayer.dev/documentation/goodreads/endpoints/book-reviews) · [`review_comments`](https://fetchlayer.dev/documentation/goodreads/endpoints/review-comments) · [`book_editions`](https://fetchlayer.dev/documentation/goodreads/endpoints/book-editions) · [`search_books`](https://fetchlayer.dev/documentation/goodreads/endpoints/search-books) · [`search_authors`](https://fetchlayer.dev/documentation/goodreads/endpoints/search-authors) · [`author_profile`](https://fetchlayer.dev/documentation/goodreads/endpoints/author-profile) · [`author_books`](https://fetchlayer.dev/documentation/goodreads/endpoints/author-books) · [`quotes`](https://fetchlayer.dev/documentation/goodreads/endpoints/quotes) · [`series`](https://fetchlayer.dev/documentation/goodreads/endpoints/series) · [`list`](https://fetchlayer.dev/documentation/goodreads/endpoints/list) · [`resolve_url`](https://fetchlayer.dev/documentation/goodreads/endpoints/resolve-url) |
| [Product Hunt](https://fetchlayer.dev/documentation/producthunt) | `client.producthunt()` | [`search_products`](https://fetchlayer.dev/documentation/producthunt/endpoints/search-products) · [`product_detail`](https://fetchlayer.dev/documentation/producthunt/endpoints/product-detail) · [`product_comments`](https://fetchlayer.dev/documentation/producthunt/endpoints/product-comments) · [`leaderboard`](https://fetchlayer.dev/documentation/producthunt/endpoints/leaderboard) · [`topic_products`](https://fetchlayer.dev/documentation/producthunt/endpoints/topic-products) · [`collections`](https://fetchlayer.dev/documentation/producthunt/endpoints/collections) · [`user_profile`](https://fetchlayer.dev/documentation/producthunt/endpoints/user-profile) · [`media`](https://fetchlayer.dev/documentation/producthunt/endpoints/media) · [`resolve_url`](https://fetchlayer.dev/documentation/producthunt/endpoints/resolve-url) |
| [Google Maps](https://fetchlayer.dev/documentation/google-maps) | `client.google_maps()` | [`place_search`](https://fetchlayer.dev/documentation/google-maps/endpoints/place-search) · [`place_details`](https://fetchlayer.dev/documentation/google-maps/endpoints/place-details) · [`place_contacts`](https://fetchlayer.dev/documentation/google-maps/endpoints/place-contacts) · [`reviews`](https://fetchlayer.dev/documentation/google-maps/endpoints/reviews) |
| [Shopify stores](https://fetchlayer.dev/documentation/shopify-stores) | `client.shopify_stores()` | [`detect_store`](https://fetchlayer.dev/documentation/shopify-stores/endpoints/detect-store) · [`store_profile`](https://fetchlayer.dev/documentation/shopify-stores/endpoints/store-profile) · [`products`](https://fetchlayer.dev/documentation/shopify-stores/endpoints/products) · [`product_detail`](https://fetchlayer.dev/documentation/shopify-stores/endpoints/product-detail) · [`collections`](https://fetchlayer.dev/documentation/shopify-stores/endpoints/collections) · [`review_providers`](https://fetchlayer.dev/documentation/shopify-stores/endpoints/review-providers) · [`product_reviews`](https://fetchlayer.dev/documentation/shopify-stores/endpoints/product-reviews) · [`store_reviews`](https://fetchlayer.dev/documentation/shopify-stores/endpoints/store-reviews) · [`media`](https://fetchlayer.dev/documentation/shopify-stores/endpoints/media) · [`resolve_url`](https://fetchlayer.dev/documentation/shopify-stores/endpoints/resolve-url) |
| [WooCommerce stores](https://fetchlayer.dev/documentation/woocommerce-stores) | `client.woocommerce_stores()` | [`detect_store`](https://fetchlayer.dev/documentation/woocommerce-stores/endpoints/detect-store) · [`store_profile`](https://fetchlayer.dev/documentation/woocommerce-stores/endpoints/store-profile) · [`products`](https://fetchlayer.dev/documentation/woocommerce-stores/endpoints/products) · [`product_detail`](https://fetchlayer.dev/documentation/woocommerce-stores/endpoints/product-detail) · [`categories`](https://fetchlayer.dev/documentation/woocommerce-stores/endpoints/categories) · [`review_providers`](https://fetchlayer.dev/documentation/woocommerce-stores/endpoints/review-providers) · [`product_reviews`](https://fetchlayer.dev/documentation/woocommerce-stores/endpoints/product-reviews) · [`store_reviews`](https://fetchlayer.dev/documentation/woocommerce-stores/endpoints/store-reviews) · [`media`](https://fetchlayer.dev/documentation/woocommerce-stores/endpoints/media) · [`resolve_url`](https://fetchlayer.dev/documentation/woocommerce-stores/endpoints/resolve-url) |
| [Amazon](https://fetchlayer.dev/documentation/amazon) | `client.amazon()` | [`price_check`](https://fetchlayer.dev/documentation/amazon/endpoints/price-check) · [`product_details`](https://fetchlayer.dev/documentation/amazon/endpoints/product-details) · [`search_products`](https://fetchlayer.dev/documentation/amazon/endpoints/search-products) · [`resolve_url`](https://fetchlayer.dev/documentation/amazon/endpoints/resolve-url) |
| [eBay](https://fetchlayer.dev/documentation/ebay) | `client.ebay()` | [`search_listings`](https://fetchlayer.dev/documentation/ebay/endpoints/search-listings) · [`listing_details`](https://fetchlayer.dev/documentation/ebay/endpoints/listing-details) · [`price_check`](https://fetchlayer.dev/documentation/ebay/endpoints/price-check) · [`seller_feedback`](https://fetchlayer.dev/documentation/ebay/endpoints/seller-feedback) · [`product_reviews`](https://fetchlayer.dev/documentation/ebay/endpoints/product-reviews) · [`resolve_url`](https://fetchlayer.dev/documentation/ebay/endpoints/resolve-url) |
| [AliExpress](https://fetchlayer.dev/documentation/aliexpress) | `client.aliexpress()` | [`search_products`](https://fetchlayer.dev/documentation/aliexpress/endpoints/search-products) · [`category_products`](https://fetchlayer.dev/documentation/aliexpress/endpoints/category-products) · [`product_details`](https://fetchlayer.dev/documentation/aliexpress/endpoints/product-details) · [`product_prices`](https://fetchlayer.dev/documentation/aliexpress/endpoints/product-prices) · [`product_reviews`](https://fetchlayer.dev/documentation/aliexpress/endpoints/product-reviews) · [`resolve_url`](https://fetchlayer.dev/documentation/aliexpress/endpoints/resolve-url) · [`media`](https://fetchlayer.dev/documentation/aliexpress/endpoints/media) |
| [Temu](https://fetchlayer.dev/documentation/temu) | `client.temu()` | [`product`](https://fetchlayer.dev/documentation/temu/endpoints/product) · [`price_check`](https://fetchlayer.dev/documentation/temu/endpoints/price-check) · [`resolve_url`](https://fetchlayer.dev/documentation/temu/endpoints/resolve-url) |
| [Facebook Marketplace](https://fetchlayer.dev/documentation/facebook-marketplace) | `client.facebook_marketplace()` | [`search_listings`](https://fetchlayer.dev/documentation/facebook-marketplace/endpoints/search-listings) · [`category_listings`](https://fetchlayer.dev/documentation/facebook-marketplace/endpoints/category-listings) · [`listing_detail`](https://fetchlayer.dev/documentation/facebook-marketplace/endpoints/listing-detail) · [`locations`](https://fetchlayer.dev/documentation/facebook-marketplace/endpoints/locations) · [`resolve_url`](https://fetchlayer.dev/documentation/facebook-marketplace/endpoints/resolve-url) · [`media`](https://fetchlayer.dev/documentation/facebook-marketplace/endpoints/media) |
| [Airbnb](https://fetchlayer.dev/documentation/airbnb) | `client.airbnb()` | [`search_listings`](https://fetchlayer.dev/documentation/airbnb/endpoints/search-listings) · [`listing_detail`](https://fetchlayer.dev/documentation/airbnb/endpoints/listing-detail) · [`listing_reviews`](https://fetchlayer.dev/documentation/airbnb/endpoints/listing-reviews) · [`listing_availability`](https://fetchlayer.dev/documentation/airbnb/endpoints/listing-availability) · [`resolve_url`](https://fetchlayer.dev/documentation/airbnb/endpoints/resolve-url) |
| [Booking.com](https://fetchlayer.dev/documentation/booking) | `client.booking()` | [`search_hotels`](https://fetchlayer.dev/documentation/booking/endpoints/search-hotels) · [`hotel_detail`](https://fetchlayer.dev/documentation/booking/endpoints/hotel-detail) · [`hotel_reviews`](https://fetchlayer.dev/documentation/booking/endpoints/hotel-reviews) · [`resolve_url`](https://fetchlayer.dev/documentation/booking/endpoints/resolve-url) |
| [Flights](https://fetchlayer.dev/documentation/flights) | `client.flights()` | [`search`](https://fetchlayer.dev/documentation/flights/endpoints/search) |
| [Upwork](https://fetchlayer.dev/documentation/upwork) | `client.upwork()` | [`search_jobs`](https://fetchlayer.dev/documentation/upwork/endpoints/search-jobs) · [`job_detail`](https://fetchlayer.dev/documentation/upwork/endpoints/job-detail) · [`resolve_url`](https://fetchlayer.dev/documentation/upwork/endpoints/resolve-url) |
| [MakerWorld](https://fetchlayer.dev/documentation/makerworld) | `client.makerworld()` | [`search_models`](https://fetchlayer.dev/documentation/makerworld/endpoints/search-models) · [`model_detail`](https://fetchlayer.dev/documentation/makerworld/endpoints/model-detail) · [`search_designers`](https://fetchlayer.dev/documentation/makerworld/endpoints/search-designers) · [`designer_profile`](https://fetchlayer.dev/documentation/makerworld/endpoints/designer-profile) · [`search_collections`](https://fetchlayer.dev/documentation/makerworld/endpoints/search-collections) · [`collection_detail`](https://fetchlayer.dev/documentation/makerworld/endpoints/collection-detail) · [`categories`](https://fetchlayer.dev/documentation/makerworld/endpoints/categories) · [`contests`](https://fetchlayer.dev/documentation/makerworld/endpoints/contests) · [`resolve_url`](https://fetchlayer.dev/documentation/makerworld/endpoints/resolve-url) · [`media`](https://fetchlayer.dev/documentation/makerworld/endpoints/media) |
| [Printables](https://fetchlayer.dev/documentation/printables) | `client.printables()` | [`search_models`](https://fetchlayer.dev/documentation/printables/endpoints/search-models) · [`browse_models`](https://fetchlayer.dev/documentation/printables/endpoints/browse-models) · [`model_detail`](https://fetchlayer.dev/documentation/printables/endpoints/model-detail) · [`user_profile`](https://fetchlayer.dev/documentation/printables/endpoints/user-profile) · [`user_models`](https://fetchlayer.dev/documentation/printables/endpoints/user-models) · [`user_collections`](https://fetchlayer.dev/documentation/printables/endpoints/user-collections) · [`collection_detail`](https://fetchlayer.dev/documentation/printables/endpoints/collection-detail) · [`contests`](https://fetchlayer.dev/documentation/printables/endpoints/contests) · [`contest_detail`](https://fetchlayer.dev/documentation/printables/endpoints/contest-detail) · [`filter_values`](https://fetchlayer.dev/documentation/printables/endpoints/filter-values) · [`resolve_url`](https://fetchlayer.dev/documentation/printables/endpoints/resolve-url) · [`media`](https://fetchlayer.dev/documentation/printables/endpoints/media) |
| [Google Search](https://fetchlayer.dev/documentation/google-search) | `client.google_search()` | [`search`](https://fetchlayer.dev/documentation/google-search/endpoints/search) · [`rank_check`](https://fetchlayer.dev/documentation/google-search/endpoints/rank-check) · [`autocomplete`](https://fetchlayer.dev/documentation/google-search/endpoints/autocomplete) · [`resolve_url`](https://fetchlayer.dev/documentation/google-search/endpoints/resolve-url) |
| [Bing](https://fetchlayer.dev/documentation/bing) | `client.bing()` | [`search`](https://fetchlayer.dev/documentation/bing/endpoints/search) · [`rank_check`](https://fetchlayer.dev/documentation/bing/endpoints/rank-check) · [`suggestions`](https://fetchlayer.dev/documentation/bing/endpoints/suggestions) · [`news`](https://fetchlayer.dev/documentation/bing/endpoints/news) · [`videos`](https://fetchlayer.dev/documentation/bing/endpoints/videos) · [`resolve_url`](https://fetchlayer.dev/documentation/bing/endpoints/resolve-url) |
| [DuckDuckGo](https://fetchlayer.dev/documentation/duckduckgo) | `client.duckduckgo()` | [`search`](https://fetchlayer.dev/documentation/duckduckgo/endpoints/search) · [`rank_check`](https://fetchlayer.dev/documentation/duckduckgo/endpoints/rank-check) · [`instant_answer`](https://fetchlayer.dev/documentation/duckduckgo/endpoints/instant-answer) · [`suggestions`](https://fetchlayer.dev/documentation/duckduckgo/endpoints/suggestions) · [`news`](https://fetchlayer.dev/documentation/duckduckgo/endpoints/news) · [`videos`](https://fetchlayer.dev/documentation/duckduckgo/endpoints/videos) · [`images`](https://fetchlayer.dev/documentation/duckduckgo/endpoints/images) · [`resolve_url`](https://fetchlayer.dev/documentation/duckduckgo/endpoints/resolve-url) |
| [ChatGPT (AI visibility)](https://fetchlayer.dev/documentation/chatgpt) | `client.chatgpt()` | [`mentions`](https://fetchlayer.dev/documentation/chatgpt/endpoints/mentions) · [`ai_rank`](https://fetchlayer.dev/documentation/chatgpt/endpoints/ai-rank) · [`ask`](https://fetchlayer.dev/documentation/chatgpt/endpoints/ask) · [`prompt_discovery`](https://fetchlayer.dev/documentation/chatgpt/endpoints/prompt-discovery) · [`visibility_report`](https://fetchlayer.dev/documentation/chatgpt/endpoints/visibility-report) · [`end_thread`](https://fetchlayer.dev/documentation/chatgpt/endpoints/end-thread) · [`report`](https://fetchlayer.dev/documentation/chatgpt/endpoints/report) |
| [Email Finder](https://fetchlayer.dev/documentation/email-finder) | `client.email_finder()` | [`find_email`](https://fetchlayer.dev/documentation/email-finder/endpoints/find-email) · [`resolve_target`](https://fetchlayer.dev/documentation/email-finder/endpoints/resolve-target) |
| [Web Unblocker](https://fetchlayer.dev/documentation/web-unblocker) | `client.web_unblocker()` | [`fetch`](https://fetchlayer.dev/documentation/web-unblocker/endpoints/fetch) · [`screenshot`](https://fetchlayer.dev/documentation/web-unblocker/endpoints/screenshot) |
| [Account](https://fetchlayer.dev/documentation/fetchlayer) | `client.fetchlayer()` | [`me_credits`](https://fetchlayer.dev/documentation/fetchlayer/endpoints/me-credits) |

306 endpoints across 41 platforms plus your account.
<!-- endpoints:end -->

## Pagination

List endpoints answer with `nextCursor`. Send it back (as `cursor`, or `after` on Reddit) with the same other parameters to get the next page. A `null` cursor means it was the last page. Every paginated endpoint also has a `*_pages` method, which returns a `Stream` of pages and follows the cursor for you:

```rust
use futures_util::{StreamExt, TryStreamExt};
use fetchlayer::youtube::CommentsRequest;

// At most 3 pages; each page is one billed request.
let pages: Vec<_> = client.youtube()
    .comments_pages(CommentsRequest::new("https://www.youtube.com/watch?v=dQw4w9WgXcQ"))
    .take(3)
    .try_collect()
    .await?;

// Or item by item: pages are fetched lazily, so take(50) bills only what it needs.
let comments: Vec<_> = client.youtube()
    .comments_pages(CommentsRequest::new("https://www.youtube.com/watch?v=dQw4w9WgXcQ"))
    .items()
    .take(50)
    .try_collect()
    .await?;
```

Always cap the pages (`take`). A stream also stops on its own at the last page, when `hasMore` is false, or when a cursor stops moving.

**X/Twitter search with partial results.** With `.prioritize("completeness").partial_results(true)`, the API returns what is ready within `timeoutMs` and marks the page `partial: true`. `search_pages` keeps following `nextCursor` until the rest arrives. A partial page with no results is not billed.

## Timeouts

- `ClientBuilder::timeout` (default 120 s) limits each HTTP attempt.
- Many endpoints accept `timeoutMs`, the API's own time budget (1,000 to 120,000 ms). The client fills it in from its timeout, minus 5 s, so the API answers before your client gives up. With `maxItems` or completeness, you get the pages it has rather than a dropped connection.
- If you set `.timeout_ms(...)` on a request yourself, the client waits at least `timeoutMs` + 5 s.
- When the budget runs out with nothing to return, the API answers `503 time_limit`. That isn't billed, and it isn't retried automatically (a retry would wait the whole budget again).
- AI-visibility calls (`client.chatgpt()`) can take minutes, so the client waits at least as long as each endpoint's documentation asks.

## Errors and retries

Calls return `fetchlayer::Result<T>`. An error answer from the API is `Error::Api(ApiError)`, which has `status`, `code` (an `ErrorCode` enum), `message`, `retryable`, `retry_after`, `request_id`, `missing` and the raw `body`. Branch on `code` and `retryable`, never on the message text.

```rust
use fetchlayer::{Error, ErrorCode};

match client.reddit().post(fetchlayer::reddit::PostRequest::new(url)).await {
    Ok(post) => println!("{:?}", post.title),
    Err(e) if e.code() == Some(&ErrorCode::NotFound) => println!("gone"),
    Err(e) if e.code() == Some(&ErrorCode::InsufficientCredits) => println!("top up"),
    Err(Error::Api(api)) if api.retryable => println!("try again in {:?}", api.retry_after),
    Err(e) => return Err(e),
}
```

| Status | `code` | What to do |
| --- | --- | --- |
| 400 | `invalid_input` | Fix the parameter named in the message (`missing` lists absent ones). Don't retry unchanged. |
| 401 | `unauthorized` | The key is missing or wrong. Check `FETCHLAYER_API_KEY`. |
| 402 | `insufficient_credits` | Out of credits. Top up at [fetchlayer.dev/pricing](https://fetchlayer.dev/pricing). |
| 403 | `forbidden` | This key can't make this request. |
| 404 | `not_found` | The target doesn't exist or isn't public. Don't retry. |
| 429 | `quota_exceeded`, `spend_cap_reached` | An account limit was reached. Check `retryable` and `retry_after`. |
| 503 | `accounts_unavailable`, `search_unavailable`, `results_not_ready`, `temporarily_unavailable`, `time_limit` | Retryable and not billed. The client retries automatically (except `time_limit`). |
| 5xx | `internal_error`, `upstream_error` | Retry later. Quote `request_id` if it persists. |

**Automatic retries:** by default a 429 or 503 is repeated up to 2 times when the API marks it `retryable: true` (a 429 without that flag is never retried). The client waits as long as `Retry-After` says (capped at 60 s), or backs off exponentially from 1 s. Configure it with `RetryPolicy`:

```rust
use fetchlayer::RetryPolicy;
use std::time::Duration;

let client = fetchlayer::Client::builder_from_env()
    .retry_policy(RetryPolicy::default().max_retries(5).max_wait(Duration::from_secs(30)))
    .build()?;
```

Transport errors (connection reset, client timeout) are not retried by default, because the API may already have run, and billed, the request. Opt in with `.retry_connect_errors(true)`.

## Blocking client

Enable the `blocking` feature to use it without async code:

```toml
fetchlayer = { version = "0.1", features = ["blocking"] }
```

```rust
let client = fetchlayer::blocking::Client::from_env()?;
let res = client.google_search().search(fetchlayer::google_search::SearchRequest::new("rust web framework"))?;
let posts: Vec<_> = client.reddit()
    .search_pages(fetchlayer::reddit::SearchRequest::new("axum"))
    .items()
    .take(40)
    .collect::<Result<_, _>>()?;
```

## Cargo features

| Feature | Default | What it does |
| --- | --- | --- |
| `rustls` | yes | TLS with rustls |
| `native-tls` | no | TLS with the platform's library instead |
| `all-platforms` | yes | Every platform module |
| `reddit`, `twitter`, `google-search`, … | via `all-platforms` | One platform each (feature name = docs slug) |
| `blocking` | no | `fetchlayer::blocking::Client` |

To cut compile time, turn off the defaults and list only what you use:

```toml
fetchlayer = { version = "0.1", default-features = false, features = ["rustls", "reddit", "twitter"] }
```

## Anything else

- **Credits left:** `client.credits().await?`
- **Files:** `/media` endpoints (images, videos, ad creatives) return `fetchlayer::Media`, with `bytes`, `content_type` and `filename`. See `examples/media_download.rs`.
- **Untyped calls:** `client.post_raw("reddit/search", &json!({"query": "tokio"}))` returns a `serde_json::Value`, for endpoints newer than your SDK version.
- **Your own HTTP client** (custom TLS, connection pool, timeouts): `ClientBuilder::http_client(reqwest::Client)`.

## Use with AI agents / MCP

**Use it from your AI agent (no code):**

```bash
npx fetchlayer            # or one platform: npx fetchlayer reddit | x | youtube | amazon
```

This finds Claude Code, Codex, Cursor, VS Code, Antigravity, OpenCode and Hermes on your machine, signs you up free and adds the [FetchLayer MCP server](https://fetchlayer.dev/mcp) (`https://mcp.fetchlayer.dev`) to each one.

**Use it from code:** copy this block into an agent's context:

```text
Rust crate `fetchlayer` (FetchLayer public-data API, 41 platforms).
Install: cargo add fetchlayer; cargo add tokio --features full
Auth: env FETCHLAYER_API_KEY (get one at https://fetchlayer.dev/signin).
Use:  let client = fetchlayer::Client::from_env()?;
      let page = client.reddit().search(fetchlayer::reddit::SearchRequest::new("query").limit(10)).await?;
Pattern: client.<platform>().<endpoint>(<Endpoint>Request::new(required).<optional>(v)) -> <Endpoint>Response
Paging: <endpoint>_pages(req) is a Stream; .items() streams items; always .take(n).
Errors: fetchlayer::Error::Api { code, retryable, retry_after, request_id }; 429/503 auto-retried.
Every method: https://github.com/fetchlayer-dev/fetchlayer-rust/blob/main/llms.txt
```

Coding agents should read [AGENTS.md](AGENTS.md). [llms.txt](llms.txt) lists every method with its request and response type and docs link.

## Cost

Each successful request (one page) costs one request credit, on pay-as-you-go at $1.99 per 1,000 requests. See [pricing](https://fetchlayer.dev/pricing). Failed requests (errors, timeouts, 400s, 503s) are not billed. Keep costs predictable: set `limit`, cap pages with `take`, and don't re-fetch what you already have.

## FAQ

**What is FetchLayer?**
FetchLayer is the public-data API for 41 platforms: one API key gets JSON from Reddit, X/Twitter, TikTok, Instagram, YouTube, reviews, ads, stores and search, over REST or as an MCP server, with official SDKs like this one. You pay per request, and the first 30 requests are free.

**Is this an official FetchLayer SDK?**
Yes. It is maintained by FetchLayer at [fetchlayer-dev/fetchlayer-rust](https://github.com/fetchlayer-dev/fetchlayer-rust).

**Do I need Reddit, X or Google API credentials?**
No. One FetchLayer API key covers every platform.

**What happens when FetchLayer adds a field or an endpoint?**
New fields appear in each struct's `extra` map until the next SDK release types them. A new endpoint can be called right away with `post_raw`. Your code keeps compiling and running either way.

**Why are response fields `Option`?**
Public platforms omit data all the time (a deleted author, a hidden count). `Option` makes that explicit, so a missing value can never become a panic or a failed call.

**How are the types made?**
A generator in [`codegen/`](codegen/) reads FetchLayer's OpenAPI specs and writes the typed modules. Every response type is then checked against live API responses, and the corrections are kept in `codegen/overrides.json`. Re-run it with `python3 codegen/fetch_specs.py && python3 codegen/generate.py && cargo fmt`.

**Can I use it with Tokio only?**
The async client needs a Tokio runtime (reqwest). Use the `blocking` feature for synchronous code.

**What does a 429 mean?**
There are no fixed rate limits. Shared infrastructure adapts to demand, so requests can be slower when demand is high. A guaranteed requests-per-second rate exists only on dedicated enterprise plans. A 429 comes from your own account's quota or spend cap; retryable ones are retried for you.

## Examples

`cargo run --example <name>` with `FETCHLAYER_API_KEY` set:

| Example | What it shows |
| --- | --- |
| [`reddit_search`](examples/reddit_search.rs) | Search Reddit, read scores and titles |
| [`twitter_search`](examples/twitter_search.rs) | X/Twitter search, page streams, partial results |
| [`tiktok_user_videos`](examples/tiktok_user_videos.rs) | A TikTok account's latest videos |
| [`instagram_profile`](examples/instagram_profile.rs) | An Instagram profile and its stats |
| [`youtube_comments`](examples/youtube_comments.rs) | Stream YouTube comments with a cap |
| [`google_search`](examples/google_search.rs) | Google results and the AI overview |
| [`amazon_search`](examples/amazon_search.rs) | Amazon search under a price cap |
| [`trustpilot_reviews`](examples/trustpilot_reviews.rs) | Filtered Trustpilot reviews |
| [`media_download`](examples/media_download.rs) | Download a file through `/media` |
| [`errors`](examples/errors.rs) | Error codes, retries, credits, raw calls |
| [`blocking`](examples/blocking.rs) | The blocking client (`--features blocking`) |

## Related SDKs

- [fetchlayer-dev/fetchlayer-js](https://github.com/fetchlayer-dev/fetchlayer-js): every platform, for JavaScript and TypeScript
- [fetchlayer-dev/fetchlayer-python](https://github.com/fetchlayer-dev/fetchlayer-python): every platform, for Python
- [fetchlayer-dev/fetchlayer-go](https://github.com/fetchlayer-dev/fetchlayer-go): every platform, for Go
- [fetchlayer-dev/reddit-scraper-js](https://github.com/fetchlayer-dev/reddit-scraper-js): Reddit SDK for JavaScript and TypeScript
- [fetchlayer-dev/twitter-scraper-js](https://github.com/fetchlayer-dev/twitter-scraper-js): X/Twitter SDK for JavaScript and TypeScript
- [fetchlayer-dev/youtube-scraper-js](https://github.com/fetchlayer-dev/youtube-scraper-js): YouTube SDK for JavaScript and TypeScript
- [fetchlayer-dev/appstore-scraper-js](https://github.com/fetchlayer-dev/appstore-scraper-js): App Store SDK for JavaScript and TypeScript
- [fetchlayer-dev/tiktok-scraper-js](https://github.com/fetchlayer-dev/tiktok-scraper-js): TikTok SDK for JavaScript and TypeScript
- All SDKs: [github.com/fetchlayer-dev](https://github.com/fetchlayer-dev)

## Links

[Docs](https://fetchlayer.dev/documentation) · [API reference (docs.rs)](https://docs.rs/fetchlayer) · [MCP server](https://fetchlayer.dev/mcp) · [Pricing](https://fetchlayer.dev/pricing) · [Status](https://status.fetchlayer.dev/) · [Support](https://github.com/fetchlayer-dev/fetchlayer-rust/issues)

## License

MIT. See [LICENSE](LICENSE).
