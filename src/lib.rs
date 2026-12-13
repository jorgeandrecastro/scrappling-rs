//! # scrappling-rs
//!
//! A lightweight web scraper: fetch a page over HTTP, then extract the text
//! of every element matching a CSS selector.
//!
//! The crate works both as a library and as an interactive terminal UI
//! (binary, enabled by the default `tui` feature).
//!
//! ## Library usage
//!
//! Parse an HTML string you already have (no network needed):
//!
//! ```
//! let html = "<a class='title'>Hello</a> <a class='title'>World</a>";
//! let titles = scrappling_rs::parse_html(html, ".title").unwrap();
//! assert_eq!(titles, vec!["Hello".to_string(), "World".to_string()]);
//! ```
//!
//! Or fetch and scrape a URL directly (see [`scrape_url`]). For repeated
//! requests, reuse a [`Scraper`] so the underlying HTTP client (and its
//! connection pool) is built only once.
//!
//! With the optional `browser` feature, JavaScript-heavy (client-side
//! rendered) pages can be scraped through a headless Chromium instead —
//! see `BrowserScraper`, `scrape_url_rendered` and `scrape_url_auto`.

use std::time::Duration;

use scraper::{Html, Selector};
use thiserror::Error;

#[cfg(feature = "browser")]
mod browser;

#[cfg(feature = "browser")]
pub use browser::{BrowserScraper, scrape_url_auto, scrape_url_rendered};

/// Default `User-Agent` sent with requests, to avoid being blocked by
/// sites that reject unknown clients.
pub const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64; rv:120.0) Gecko/20100101 Firefox/120.0";

/// Default timeout applied to HTTP requests.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Errors that can occur while scraping.
#[derive(Debug, Error)]
pub enum ScrapError {
    /// The CSS selector could not be parsed.
    #[error("invalid CSS selector `{selector}`: {message}")]
    InvalidSelector {
        /// The offending selector, as provided by the caller.
        selector: String,
        /// Human-readable parser diagnostic.
        message: String,
    },
    /// The HTTP request itself failed (network error, non-success status
    /// code, invalid URL, body decoding, ...).
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    /// The headless-browser path failed (browser executable not found,
    /// navigation or JavaScript-rendering error). Only produced when the
    /// `browser` feature is enabled.
    #[error("browser rendering failed: {0}")]
    Browser(String),
}

/// Result type alias using [`ScrapError`].
pub type Result<T> = std::result::Result<T, ScrapError>;

/// Parses and validates a CSS selector, mapping parse failures to
/// [`ScrapError::InvalidSelector`].
fn parse_selector(css_selector: &str) -> Result<Selector> {
    Selector::parse(css_selector).map_err(|e| ScrapError::InvalidSelector {
        selector: css_selector.to_string(),
        message: e.to_string(),
    })
}

/// Normalizes the text content of an element: collapses runs of whitespace
/// into single spaces and trims the ends.
fn normalize_text(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Extracts the text of every element matching `css_selector` in `html`.
///
/// This is the offline core of the crate: no network access is performed,
/// which makes it trivial to test.
///
/// Elements whose text is empty after normalization are skipped.
///
/// # Errors
///
/// Returns [`ScrapError::InvalidSelector`] if `css_selector` is not a valid
/// CSS selector.
///
/// # Example
///
/// ```
/// let html = "<ul><li>One</li><li> Two\n </li><li></li></ul>";
/// let items = scrappling_rs::parse_html(html, "li").unwrap();
/// assert_eq!(items, vec!["One".to_string(), "Two".to_string()]);
/// ```
pub fn parse_html(html: &str, css_selector: &str) -> Result<Vec<String>> {
    let selector = parse_selector(css_selector)?;
    let document = Html::parse_document(html);

    let mut results = Vec::new();
    for element in document.select(&selector) {
        let raw: String = element.text().collect::<Vec<_>>().join(" ");
        let text = normalize_text(&raw);
        if !text.is_empty() {
            results.push(text);
        }
    }

    Ok(results)
}

/// A reusable scraper holding a configured HTTP client.
///
/// Building a [`reqwest::Client`] once and reusing it is cheaper than
/// creating one per request (connection pooling, TLS session reuse).
#[derive(Clone)]
pub struct Scraper {
    client: reqwest::Client,
}

impl Default for Scraper {
    fn default() -> Self {
        Self::new()
    }
}

impl Scraper {
    /// Creates a scraper with the default user agent and timeout.
    ///
    /// # Panics
    ///
    /// Panics if the underlying TLS backend cannot be initialized. Use
    /// [`Scraper::try_new`] if you need to handle that failure.
    pub fn new() -> Self {
        Self::try_new().expect("failed to build HTTP client")
    }

    /// Creates a scraper, returning any client-construction error.
    pub fn try_new() -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(DEFAULT_USER_AGENT)
            .timeout(DEFAULT_TIMEOUT)
            .build()?;
        Ok(Self { client })
    }

    /// Creates a scraper with a custom user agent.
    pub fn with_user_agent(user_agent: impl Into<String>) -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(user_agent.into())
            .timeout(DEFAULT_TIMEOUT)
            .build()?;
        Ok(Self { client })
    }

    /// Fetches `url` and returns the normalized text of every element
    /// matching `css_selector`.
    ///
    /// The selector is validated *before* any network request, so an
    /// invalid selector fails fast without hitting the server. A non-
    /// success HTTP status (4xx/5xx) is reported as an error.
    ///
    /// # Errors
    ///
    /// * [`ScrapError::InvalidSelector`] for an invalid CSS selector.
    /// * [`ScrapError::Http`] for network failures and HTTP error statuses.
    pub async fn scrape_url(&self, url: &str, css_selector: &str) -> Result<Vec<String>> {
        let selector = parse_selector(css_selector)?;

        let html_content = self
            .client
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;

        let document = Html::parse_document(&html_content);
        let mut results = Vec::new();
        for element in document.select(&selector) {
            let raw: String = element.text().collect::<Vec<_>>().join(" ");
            let text = normalize_text(&raw);
            if !text.is_empty() {
                results.push(text);
            }
        }

        Ok(results)
    }

    /// Parses `html` with this scraper's selector handling. Equivalent to
    /// the free [`parse_html`] function; provided for API symmetry.
    pub fn parse_html(&self, html: &str, css_selector: &str) -> Result<Vec<String>> {
        parse_html(html, css_selector)
    }
}

/// Fetches `url` and returns the normalized text of every element matching
/// `css_selector`.
///
/// Convenience wrapper that builds a one-off [`Scraper`]. Prefer reusing a
/// [`Scraper`] when scraping multiple pages.
///
/// # Errors
///
/// * [`ScrapError::InvalidSelector`] for an invalid CSS selector.
/// * [`ScrapError::Http`] for network failures and HTTP error statuses.
///
/// # Example
///
/// ```no_run
/// # async fn run() -> scrappling_rs::Result<()> {
/// let titles = scrappling_rs::scrape_url(
///     "https://news.ycombinator.com",
///     ".titleline > a",
/// )
/// .await?;
/// for title in titles {
///     println!("{title}");
/// }
/// # Ok(())
/// # }
/// ```
pub async fn scrape_url(url: &str, css_selector: &str) -> Result<Vec<String>> {
    Scraper::try_new()?.scrape_url(url, css_selector).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_matching_text_in_order() {
        let html = "<h1>Hello</h1><p>skip me</p><h1>World</h1>";
        let out = parse_html(html, "h1").unwrap();
        assert_eq!(out, vec!["Hello".to_string(), "World".to_string()]);
    }

    #[test]
    fn normalizes_whitespace_and_skips_empty_elements() {
        let html = "<li>  spaced\n\t out </li><li></li><li>   </li>";
        let out = parse_html(html, "li").unwrap();
        assert_eq!(out, vec!["spaced out".to_string()]);
    }

    #[test]
    fn joins_nested_text() {
        let html = "<div class='card'>Title <span>inner</span> tail</div>";
        let out = parse_html(html, ".card").unwrap();
        assert_eq!(out, vec!["Title inner tail".to_string()]);
    }

    #[test]
    fn no_matches_returns_empty_vec() {
        let out = parse_html("<p>nothing here</p>", ".missing").unwrap();
        assert!(out.is_empty());
    }

    #[test]
    fn invalid_selector_is_an_error_naming_the_selector() {
        let err = parse_html("<p>x</p>", "!!!invalid").unwrap_err();
        match err {
            ScrapError::InvalidSelector { selector, message } => {
                assert_eq!(selector, "!!!invalid");
                assert!(!message.is_empty());
            }
            other => panic!("expected InvalidSelector, got {other:?}"),
        }
    }

    #[test]
    fn class_and_child_selectors_work() {
        let html = "<div class='titleline'><a>Story</a></div>\
                    <div class='other'><a>Nope</a></div>";
        let out = parse_html(html, ".titleline > a").unwrap();
        assert_eq!(out, vec!["Story".to_string()]);
    }

    #[test]
    fn scraper_parse_html_matches_free_function() {
        let scraper = Scraper::default();
        let html = "<span>x</span>";
        assert_eq!(
            scraper.parse_html(html, "span").unwrap(),
            parse_html(html, "span").unwrap()
        );
    }
}
