//! Cursor pagination as async streams.
//!
//! Every endpoint that pages with `cursor` / `nextCursor` has a `*_pages`
//! method that returns [`Pages`]: a stream of whole responses that follows
//! `nextCursor` until the last page. Call [`Pages::items`] for a stream of the
//! listed items instead.
//!
//! ```no_run
//! use futures_util::{StreamExt, TryStreamExt};
//! use fetchlayer::reddit::SearchRequest;
//!
//! # async fn run() -> fetchlayer::Result<()> {
//! let client = fetchlayer::Client::from_env()?;
//! // The first 3 pages, one request each.
//! let pages: Vec<_> = client
//!     .reddit()
//!     .search_pages(SearchRequest::new("tokio"))
//!     .take(3)
//!     .try_collect()
//!     .await?;
//! // Or item by item, stopping after 100 items.
//! let posts: Vec<_> = client
//!     .reddit()
//!     .search_pages(SearchRequest::new("tokio"))
//!     .items()
//!     .take(100)
//!     .try_collect()
//!     .await?;
//! # Ok(()) }
//! ```

use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::Stream;
use futures_util::stream::{self, StreamExt};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::{Client, Result};

/// A request that takes a `cursor`.
pub trait CursorRequest: Serialize + Send + Sync + 'static {
    /// Set the cursor (`cursor`, or `after` on Reddit) for the next page.
    fn set_cursor(&mut self, cursor: Option<String>);
    /// The cursor this request starts from.
    fn cursor(&self) -> Option<&str>;
}

/// A response that carries `nextCursor`.
pub trait CursorPage: DeserializeOwned + Send + 'static {
    /// The cursor for the next page, if there is one.
    fn next_cursor(&self) -> Option<&str>;
    /// The API's `hasMore` flag, when the endpoint sends it.
    fn has_more(&self) -> Option<bool> {
        None
    }
    /// `partial: true` (X/Twitter search with `partialResults`): more results
    /// for this same page are still coming at `nextCursor`.
    fn is_partial(&self) -> bool {
        false
    }
}

/// A response with one main list (posts, comments, reviews, ...).
pub trait HasItems {
    /// One listed item.
    type Item;
    /// Take the list out of the response.
    fn into_items(self) -> Vec<Self::Item>;
}

/// Whether a stream should ask for another page after `page`, given the
/// cursor that produced it. Returns the next cursor.
#[allow(dead_code)] // unused when no enabled platform paginates
pub(crate) fn next_cursor_after<T: CursorPage>(page: &T, current: Option<&str>) -> Option<String> {
    let next = page
        .next_cursor()
        .map(str::trim)
        .filter(|c| !c.is_empty())?;
    if page.is_partial() {
        return Some(next.to_owned());
    }
    if page.has_more() == Some(false) {
        return None;
    }
    // A cursor that does not move would loop forever.
    if current == Some(next) {
        return None;
    }
    Some(next.to_owned())
}

/// A stream of pages. See the [module docs](self).
#[must_use = "streams do nothing unless polled"]
pub struct Pages<T> {
    inner: Pin<Box<dyn Stream<Item = Result<T>> + Send>>,
}

impl<T> std::fmt::Debug for Pages<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pages { .. }")
    }
}

impl<T> Stream for Pages<T> {
    type Item = Result<T>;
    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.inner.as_mut().poll_next(cx)
    }
}

impl<T: HasItems + Send + 'static> Pages<T>
where
    T::Item: Send + 'static,
{
    /// A stream of the items on every page, in order. Pages are fetched as the
    /// stream is read, so `take(n)` only bills the pages it needs.
    pub fn items(self) -> Items<T::Item> {
        let s = self
            .map(|page| {
                let v: Vec<Result<T::Item>> = match page {
                    Ok(p) => p.into_items().into_iter().map(Ok).collect(),
                    Err(e) => vec![Err(e)],
                };
                stream::iter(v)
            })
            .flatten();
        Items { inner: Box::pin(s) }
    }
}

/// A stream of items across pages. Made by [`Pages::items`].
#[must_use = "streams do nothing unless polled"]
pub struct Items<T> {
    inner: Pin<Box<dyn Stream<Item = Result<T>> + Send>>,
}

impl<T> std::fmt::Debug for Items<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Items { .. }")
    }
}

impl<T> Stream for Items<T> {
    type Item = Result<T>;
    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.inner.as_mut().poll_next(cx)
    }
}

#[allow(dead_code)] // unused when no enabled platform paginates
struct State<Req> {
    client: Client,
    path: &'static str,
    req: Req,
    cursor: Option<String>,
    timeout_ms: bool,
}

#[allow(dead_code)] // unused when no enabled platform paginates
pub(crate) fn cursor_pages<Req, Resp>(
    client: Client,
    path: &'static str,
    req: Req,
    timeout_ms: bool,
) -> Pages<Resp>
where
    Req: CursorRequest,
    Resp: CursorPage,
{
    let cursor = req.cursor().map(str::to_owned);
    let state = Some(State {
        client,
        path,
        req,
        cursor,
        timeout_ms,
    });
    let s = stream::unfold(state, |state| async move {
        let mut st = state?;
        match st
            .client
            .post_json::<Req, Resp>(st.path, &st.req, st.timeout_ms, None)
            .await
        {
            Err(e) => Some((Err(e), None)),
            Ok(page) => match next_cursor_after(&page, st.cursor.as_deref()) {
                None => Some((Ok(page), None)),
                Some(next) => {
                    st.req.set_cursor(Some(next.clone()));
                    st.cursor = Some(next);
                    Some((Ok(page), Some(st)))
                }
            },
        }
    });
    Pages { inner: Box::pin(s) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct P {
        next: Option<String>,
        more: Option<bool>,
        partial: bool,
    }
    impl CursorPage for P {
        fn next_cursor(&self) -> Option<&str> {
            self.next.as_deref()
        }
        fn has_more(&self) -> Option<bool> {
            self.more
        }
        fn is_partial(&self) -> bool {
            self.partial
        }
    }
    fn p(next: Option<&str>, more: Option<bool>, partial: bool) -> P {
        P {
            next: next.map(Into::into),
            more,
            partial,
        }
    }

    #[test]
    fn stop_rules() {
        assert_eq!(
            next_cursor_after(&p(Some("b"), None, false), Some("a")).as_deref(),
            Some("b")
        );
        assert_eq!(
            next_cursor_after(&p(None, Some(true), false), Some("a")),
            None
        );
        assert_eq!(next_cursor_after(&p(Some(""), None, false), None), None);
        assert_eq!(
            next_cursor_after(&p(Some("b"), Some(false), false), None),
            None
        );
        assert_eq!(
            next_cursor_after(&p(Some("a"), Some(true), false), Some("a")),
            None
        );
        // A partial page keeps going, even on the same cursor.
        assert_eq!(
            next_cursor_after(&p(Some("a"), Some(false), true), Some("a")).as_deref(),
            Some("a")
        );
    }
}
