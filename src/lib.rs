//! # FetchLayer Rust SDK
//!
//! The official Rust SDK for [FetchLayer](https://fetchlayer.dev/), the
//! public-data API for 41 platforms: Reddit, X/Twitter, TikTok, Instagram,
//! YouTube, Threads, Bluesky, app stores, ad libraries, review sites, Shopify,
//! Amazon, eBay, Google/Bing/DuckDuckGo search and more. Every endpoint is a
//! typed async method; every response is a typed struct.
//!
//! ## Quick start
//!
//! ```no_run
//! # async fn run() -> fetchlayer::Result<()> {
//! let client = fetchlayer::Client::from_env()?; // reads FETCHLAYER_API_KEY
//! let req = fetchlayer::reddit::SearchRequest::new("rust async").sort("new");
//! let page = client.reddit().search(req).await?;
//! for post in &page.items { println!("{:?} {:?}", post.score, post.title); }
//! # Ok(()) }
//! ```
//!
//! Install with `cargo add fetchlayer tokio --features tokio/full`, then get an
//! API key at <https://fetchlayer.dev/signin>.
//!
//! ## How the crate is laid out
//!
//! * [`Client`]: one per app, cheap to clone. `client.<platform>()` returns
//!   that platform's endpoints, e.g. [`Client::reddit`], [`Client::twitter`],
//!   [`Client::tiktok`]. The full list is in [`PLATFORMS`].
//! * One module per platform ([`reddit`], [`twitter`], ...), each with a
//!   `XxxRequest` (builder-style parameters) and `XxxResponse` per endpoint.
//! * Response structs keep fields this version does not know in `extra`, and a
//!   field whose type drifts is left empty instead of failing the call. New API
//!   fields never break your build or your running code.
//! * Request and response structs are `#[non_exhaustive]`: build requests with
//!   `XxxRequest::new(required...)` and the setter methods.
//!
//! ## Errors and retries
//!
//! Calls return [`Result`]. An error answer from the API is
//! [`Error::Api`] with the API's stable [`ErrorCode`], its `retryable` flag,
//! the `Retry-After` delay and the request id. By default the client retries a
//! **429** or **503** up to 2 times, waiting as long as `Retry-After` says (see
//! [`RetryPolicy`]). A 503 is not billed.
//!
//! ```no_run
//! # async fn run(client: fetchlayer::Client) {
//! use fetchlayer::{Error, ErrorCode};
//! match client.twitter().user_profile_details(fetchlayer::twitter::UserProfileDetailsRequest::new("nasa")).await {
//!     Ok(profile) => println!("{profile:?}"),
//!     Err(e) if e.code() == Some(&ErrorCode::InsufficientCredits) => eprintln!("top up at https://fetchlayer.dev/pricing"),
//!     Err(Error::Api(api)) => eprintln!("{} (request id {:?})", api.message, api.request_id),
//!     Err(e) => eprintln!("{e}"),
//! }
//! # }
//! ```
//!
//! ## Timeouts
//!
//! [`ClientBuilder::timeout`] (default 120 s) limits each attempt. Endpoints
//! that accept `timeoutMs` are sent that limit minus 5 s automatically, so the
//! API answers before your client would give up, with the pages it has instead
//! of nothing. Set `.timeout_ms(...)` on a request to choose it yourself; the
//! client then waits at least `timeoutMs` + 5 s. When the budget runs out with
//! nothing to return the API answers `503 time_limit` (not billed), which is
//! not retried automatically.
//!
//! ## Pagination
//!
//! Endpoints that page with `cursor`/`nextCursor` also have a `*_pages`
//! method returning a [`Pages`] stream; `.items()` turns it into a stream of
//! items. See [`pagination`].
//!
//! ## Blocking
//!
//! Enable the `blocking` feature for [`blocking::Client`], with the same
//! methods without `async`.
//!
//! ## Cargo features
//!
//! * `rustls` (default) or `native-tls`: TLS backend.
//! * `all-platforms` (default): every platform module. Turn default features
//!   off and list just the platforms you use (`reddit`, `twitter`,
//!   `google-search`, ...) to cut compile time.
//! * `blocking`: the synchronous client.
//!
//! ## Use with AI agents and MCP
//!
//! The same API is available to AI agents as an MCP server at
//! <https://mcp.fetchlayer.dev> (setup: <https://fetchlayer.dev/mcp>). For code an agent
//! writes, this crate is the typed path: one `Client::from_env()` and a method
//! per endpoint, named after the endpoint's path.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]
#![forbid(unsafe_code)]

#[cfg(feature = "blocking")]
#[cfg_attr(docsrs, doc(cfg(feature = "blocking")))]
pub mod blocking;
mod client;
pub(crate) mod de;
mod error;
mod generated;
pub mod pagination;

pub use client::{
    Client, ClientBuilder, Media, RetryPolicy, API_KEY_ENV, BASE_URL_ENV, DEFAULT_BASE_URL,
    DEFAULT_TIMEOUT,
};
pub use error::{ApiError, Error, ErrorCode, Result};
pub use generated::*;
pub use pagination::{Items, Pages};

/// Re-exported so you can use `serde_json::Value` fields without adding the crate.
pub use serde_json;
