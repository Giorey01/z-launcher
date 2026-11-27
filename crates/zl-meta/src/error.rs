//! Error types for metadata scraping and resolution.

use thiserror::Error;

/// Errors produced during metadata scraping and orchestration.
#[derive(Debug, Error)]
pub enum MetaError {
    /// Network connection or HTTP request failed.
    #[error("Network error: {0}")]
    Network(String),

    /// Missing or invalid API credentials for source.
    #[error("Authentication required for {scraper_id}")]
    AuthRequired {
        /// The scraper source identifier.
        scraper_id: String,
    },

    /// The source's daily allowance of requests is used up.
    #[error("Quota exceeded for {scraper_id}")]
    QuotaExceeded {
        /// The scraper source identifier.
        scraper_id: String,
    },

    /// The source cannot be used now: this build's developer credentials are refused, or the
    /// service is closed.
    #[error("{scraper_id} unavailable")]
    Unavailable {
        /// The scraper source identifier.
        scraper_id: String,
    },

    /// No matching metadata found for game query.
    #[error("No metadata found for game")]
    NotFound,

    /// Failed to parse or serialize metadata payload.
    #[error("Data parsing error: {0}")]
    Parse(String),

    /// A site answered with a status the caller must judge (a refused token, a moved endpoint).
    #[error("HTTP status {0}")]
    Status(u16),

    /// HowLongToBeat gave no search token.
    #[error("No search token")]
    NoToken,

    /// A site said "too many requests" (429): nothing more is asked until a pause has passed.
    #[error("Rate limited")]
    RateLimited,

    /// Underlying database error.
    #[error("Database error: {0}")]
    Db(#[from] zl_db::DbError),
}
