//! A synchronous client, for scripts and code without an async runtime.
//!
//! Enable the `blocking` feature. Every endpoint has the same name and types
//! as on the async [`crate::Client`], and `*_pages` methods return iterators.
//!
//! ```no_run
//! # #[cfg(feature = "blocking")]
//! # fn run() -> fetchlayer::Result<()> {
//! use fetchlayer::reddit::SearchRequest;
//!
//! let client = fetchlayer::blocking::Client::from_env()?;
//! let page = client.reddit().search(SearchRequest::new("rust"))?;
//! println!("{} posts", page.items.len());
//! # Ok(()) }
//! ```
//!
//! Do not call it from inside an async runtime (it would block the runtime's
//! thread); use the async client there.

use std::future::Future;
use std::sync::Arc;

use futures_util::StreamExt;

use crate::{ClientBuilder, Error, Pages, Result};

/// The blocking FetchLayer client. Cheap to clone.
#[derive(Clone, Debug)]
pub struct Client {
    inner: crate::Client,
    rt: Arc<tokio::runtime::Runtime>,
}

impl Client {
    /// A client with this API key and default settings.
    pub fn new(api_key: impl Into<String>) -> Result<Self> {
        Self::from_async(crate::Client::new(api_key)?)
    }

    /// A client configured from `FETCHLAYER_API_KEY` (and optional `FETCHLAYER_BASE_URL`).
    pub fn from_env() -> Result<Self> {
        Self::from_async(crate::Client::from_env()?)
    }

    /// Build from a [`ClientBuilder`], e.g. `Client::from_builder(fetchlayer::Client::builder().api_key(k))`.
    pub fn from_builder(builder: ClientBuilder) -> Result<Self> {
        Self::from_async(builder.build()?)
    }

    /// Wrap an async client.
    pub fn from_async(inner: crate::Client) -> Result<Self> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| Error::Config(format!("could not start the blocking runtime: {e}")))?;
        Ok(Self {
            inner,
            rt: Arc::new(rt),
        })
    }

    /// The async client this wraps.
    pub fn inner(&self) -> &crate::Client {
        &self.inner
    }

    /// The credits left on the account that owns the API key.
    #[cfg(feature = "fetchlayer")]
    pub fn credits(&self) -> Result<f64> {
        self.block_on(self.inner.credits())
    }

    /// Call any JSON endpoint without types. See [`crate::Client::post_raw`].
    pub fn post_raw(&self, path: &str, body: &serde_json::Value) -> Result<serde_json::Value> {
        self.block_on(self.inner.post_raw(path, body))
    }

    pub(crate) fn block_on<F: Future>(&self, f: F) -> F::Output {
        self.rt.block_on(f)
    }

    #[allow(dead_code)]
    pub(crate) fn iter<T>(&self, pages: Pages<T>) -> PageIter<T> {
        PageIter {
            rt: self.rt.clone(),
            pages,
        }
    }
}

/// An iterator over pages, fetched one at a time as you iterate.
pub struct PageIter<T> {
    rt: Arc<tokio::runtime::Runtime>,
    pages: Pages<T>,
}

impl<T> std::fmt::Debug for PageIter<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PageIter { .. }")
    }
}

impl<T> Iterator for PageIter<T> {
    type Item = Result<T>;
    fn next(&mut self) -> Option<Self::Item> {
        self.rt.block_on(self.pages.next())
    }
}

impl<T: crate::pagination::HasItems + Send + 'static> PageIter<T>
where
    T::Item: Send + 'static,
{
    /// Iterate over the items on every page instead of the pages.
    pub fn items(self) -> ItemIter<T::Item> {
        ItemIter {
            rt: self.rt,
            items: self.pages.items(),
        }
    }
}

/// An iterator over items across pages. Made by [`PageIter::items`].
pub struct ItemIter<T> {
    rt: Arc<tokio::runtime::Runtime>,
    items: crate::pagination::Items<T>,
}

impl<T> std::fmt::Debug for ItemIter<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ItemIter { .. }")
    }
}

impl<T> Iterator for ItemIter<T> {
    type Item = Result<T>;
    fn next(&mut self) -> Option<Self::Item> {
        self.rt.block_on(self.items.next())
    }
}
