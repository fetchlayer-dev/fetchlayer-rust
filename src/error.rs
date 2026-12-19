//! Errors returned by the SDK.

use std::fmt;
use std::time::Duration;

/// Result alias used across the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong with a call.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// FetchLayer answered with an error status (4xx/5xx). Branch on
    /// [`ApiError::code`] and [`ApiError::retryable`], not on the message.
    Api(Box<ApiError>),
    /// The request never got an answer: DNS, TLS, connection reset, or the
    /// client-side timeout ran out.
    Http(reqwest::Error),
    /// A 2xx answer whose body was not the JSON this SDK expected.
    Decode {
        /// What serde reported.
        source: serde_json::Error,
        /// The start of the body, for debugging (at most 2 KB).
        body_snippet: String,
        /// The `X-Request-Id` of the response, if any.
        request_id: Option<String>,
    },
    /// The client was set up wrong (no API key, bad base URL, ...).
    Config(String),
}

impl Error {
    /// The API error, when FetchLayer answered with one.
    pub fn api(&self) -> Option<&ApiError> {
        match self {
            Error::Api(e) => Some(e),
            _ => None,
        }
    }

    /// The API's error code, e.g. [`ErrorCode::InsufficientCredits`].
    pub fn code(&self) -> Option<&ErrorCode> {
        self.api().map(|e| &e.code)
    }

    /// The HTTP status of an API error.
    pub fn status(&self) -> Option<u16> {
        self.api().map(|e| e.status)
    }

    /// Whether asking again can succeed. For API errors this is the API's own
    /// `retryable` flag; connection errors and timeouts count as retryable.
    pub fn is_retryable(&self) -> bool {
        match self {
            Error::Api(e) => e.retryable,
            Error::Http(e) => e.is_timeout() || e.is_connect(),
            _ => false,
        }
    }

    /// How long the API asked you to wait before retrying (`Retry-After`).
    pub fn retry_after(&self) -> Option<Duration> {
        self.api().and_then(|e| e.retry_after)
    }

    /// The `X-Request-Id` to quote when reporting a problem.
    pub fn request_id(&self) -> Option<&str> {
        match self {
            Error::Api(e) => e.request_id.as_deref(),
            Error::Decode { request_id, .. } => request_id.as_deref(),
            _ => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Api(e) => e.fmt(f),
            Error::Http(e) => write!(f, "fetchlayer: request failed: {e}"),
            Error::Decode {
                source, request_id, ..
            } => {
                write!(f, "fetchlayer: could not decode the response: {source}")?;
                if let Some(id) = request_id {
                    write!(f, " (request id {id})")?;
                }
                Ok(())
            }
            Error::Config(m) => write!(f, "fetchlayer: {m}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Http(e) => Some(e),
            Error::Decode { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        Error::Http(e)
    }
}

/// An error answer from the API. Every route answers errors in this shape.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ApiError {
    /// HTTP status, e.g. 402.
    pub status: u16,
    /// The kind of error, stable across releases.
    pub code: ErrorCode,
    /// What went wrong, in words. For a 400, what to change.
    pub message: String,
    /// Whether asking again can succeed.
    pub retryable: bool,
    /// The request's id (`X-Request-Id`). Quote it when reporting a problem.
    pub request_id: Option<String>,
    /// The parsed `Retry-After` header, when the API sent one.
    pub retry_after: Option<Duration>,
    /// With `invalid_input`: the parameters that were missing.
    pub missing: Vec<String>,
    /// The full error body as sent, including fields not listed above.
    pub body: serde_json::Value,
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "fetchlayer: {} {}: {}",
            self.status,
            self.code.as_str(),
            self.message
        )?;
        if let Some(id) = &self.request_id {
            write!(f, " (request id {id})")?;
        }
        Ok(())
    }
}

impl std::error::Error for ApiError {}

macro_rules! codes {
    ($($(#[$m:meta])* $v:ident = $s:literal,)*) => {
        /// The API's `code` field. New codes may appear; they arrive as
        /// [`ErrorCode::Other`], so decide on [`ApiError::retryable`] for those.
        #[derive(Clone, Debug, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum ErrorCode {
            $($(#[$m])* $v,)*
            /// A code this SDK version does not list.
            Other(String),
        }

        impl ErrorCode {
            /// The code as the API spells it, e.g. `"insufficient_credits"`.
            pub fn as_str(&self) -> &str {
                match self {
                    $(ErrorCode::$v => $s,)*
                    ErrorCode::Other(s) => s,
                }
            }

            /// Parse the API's spelling. Unknown codes become [`ErrorCode::Other`].
            pub fn parse(s: &str) -> Self {
                match s {
                    $($s => ErrorCode::$v,)*
                    other => ErrorCode::Other(other.to_owned()),
                }
            }
        }
    };
}

codes! {
    /// The request needs fixing; the message names the field.
    InvalidInput = "invalid_input",
    /// Missing or wrong API key.
    Unauthorized = "unauthorized",
    /// Not enough credits left on the account.
    InsufficientCredits = "insufficient_credits",
    /// The key may not use this endpoint.
    Forbidden = "forbidden",
    /// The thing asked for does not exist (or is private).
    NotFound = "not_found",
    /// The thing asked for has expired.
    Expired = "expired",
    /// A rate or usage quota was hit.
    QuotaExceeded = "quota_exceeded",
    /// The account's spend cap was reached.
    SpendCapReached = "spend_cap_reached",
    /// The request was cancelled.
    Cancelled = "cancelled",
    /// The request ran out of its time limit (`timeoutMs`).
    TimeLimit = "time_limit",
    /// Try again shortly.
    TemporarilyUnavailable = "temporarily_unavailable",
    /// Posts could not be read right now.
    PostsUnavailable = "posts_unavailable",
    /// The account asked for is restricted.
    AccountRestricted = "account_restricted",
    /// Search is limited right now.
    SearchLimited = "search_limited",
    /// No capacity is free right now; retry after `Retry-After`.
    AccountsUnavailable = "accounts_unavailable",
    /// The search could not be completed right now; retry after `Retry-After`.
    SearchUnavailable = "search_unavailable",
    /// Results are still being prepared; repeat the same request.
    ResultsNotReady = "results_not_ready",
    /// A follow-up question could not be sent.
    FollowUpNotSent = "follow_up_not_sent",
    /// The store could not be reached.
    StoreUnreachable = "store_unreachable",
    /// The source platform answered with an error.
    UpstreamError = "upstream_error",
    /// The target refused the request.
    TargetBlocked = "target_blocked",
    /// The target answered with an error.
    TargetError = "target_error",
    /// The search query is longer than the platform allows.
    QueryTooLong = "query_too_long",
    /// Something failed on FetchLayer's side.
    InternalError = "internal_error",
    /// A tool failed (MCP-style error).
    ToolError = "tool_error",
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
