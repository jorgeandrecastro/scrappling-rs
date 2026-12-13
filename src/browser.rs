//! Headless-browser scraping (only compiled with the `browser` feature).
//!
//! Plain HTTP fetching cannot execute JavaScript, so client-side rendered
//! pages (pure React/Angular apps whose initial HTML is just an empty root
//! element) yield no matches. This module drives a real headless Chromium
//! via the Chrome DevTools Protocol, lets it render the page, then reuses
//! the regular [`parse_html`](crate::parse_html) extraction on the
//! resulting DOM.
//!
//! Requires a Chromium/Chrome executable on the machine at runtime; it is
//! not bundled with the crate.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use chromiumoxide::browser::{Browser, BrowserConfig};
use chromiumoxide::page::Page;
use futures::StreamExt;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep};

use crate::{DEFAULT_TIMEOUT, ScrapError, Scraper, parse_html, parse_selector};

/// How long to poll for the target selector to appear in the rendered DOM.
const SELECTOR_POLL_INTERVAL: Duration = Duration::from_millis(100);

static PROFILE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Returns a fresh, per-instance Chromium profile directory.
///
/// Sharing Chromium's default profile directory makes concurrent
/// `BrowserScraper` instances abort with a `SingletonLock` error, so each
/// launched browser gets its own throwaway profile under the temp dir.
fn unique_profile_dir() -> PathBuf {
    let n = PROFILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("scrappling-rs-chromium-{}-{n}", std::process::id()))
}

fn browser_err(e: impl std::fmt::Display) -> ScrapError {
    ScrapError::Browser(e.to_string())
}

/// Waits until `selector` matches an element in the rendered page, polling
/// until [`DEFAULT_TIMEOUT`] elapses. On timeout it proceeds anyway: the
/// selector may legitimately never appear, and parsing the rendered HTML
/// will then simply return no matches (same semantics as the HTTP path).
async fn wait_for_selector(page: &Page, selector: &str) {
    let deadline = Instant::now() + DEFAULT_TIMEOUT;
    loop {
        if page.find_element(selector).await.is_ok() {
            return;
        }
        if Instant::now() >= deadline {
            return;
        }
        sleep(SELECTOR_POLL_INTERVAL).await;
    }
}

/// A scraper backed by a headless Chromium instance.
///
/// Launching a browser is expensive, so create one `BrowserScraper` and
/// reuse it for many pages. Dropping it (or calling
/// [`BrowserScraper::close`]) shuts the browser down.
///
/// # Example
///
/// ```no_run
/// # async fn run() -> scrappling_rs::Result<()> {
/// let scraper = scrappling_rs::BrowserScraper::new().await?;
/// // Fast HTTP first, headless-browser fallback if that finds nothing:
/// let titles = scraper
///     .scrape_url_auto("https://example.com", ".titleline > a")
///     .await?;
/// # Ok(())
/// # }
/// ```
pub struct BrowserScraper {
    browser: Browser,
    handler_handle: JoinHandle<()>,
    /// Fast HTTP path used by `scrape_url_auto`.
    http: Scraper,
    /// Per-instance Chromium profile directory, removed on shutdown.
    profile_dir: PathBuf,
}

impl BrowserScraper {
    /// Launches a headless Chromium and prepares the reusable scraper.
    ///
    /// Fails with [`ScrapError::Browser`] if no Chromium/Chrome executable
    /// can be found or started.
    pub async fn new() -> crate::Result<Self> {
        let profile_dir = unique_profile_dir();
        let config = BrowserConfig::builder()
            .user_data_dir(&profile_dir)
            .build()
            .map_err(ScrapError::Browser)?;
        let (browser, mut handler) = Browser::launch(config).await.map_err(browser_err)?;

        // chromiumoxide requires the handler future to be polled for the
        // browser connection to make progress.
        let handler_handle = tokio::spawn(async move {
            while let Some(item) = handler.next().await {
                if item.is_err() {
                    break;
                }
            }
        });

        Ok(Self {
            browser,
            handler_handle,
            http: Scraper::try_new()?,
            profile_dir,
        })
    }

    /// Shuts the browser down and releases its resources.
    pub async fn close(mut self) -> crate::Result<()> {
        let result = self.browser.close().await.map_err(browser_err).map(|_| ());
        let _ = std::fs::remove_dir_all(&self.profile_dir);
        result
    }

    /// Renders `url` in headless Chromium and returns the resulting HTML.
    ///
    /// When `wait_selector` is given, waits (up to [`DEFAULT_TIMEOUT`]) for
    /// that selector to appear in the DOM before serializing the page.
    async fn render(&self, url: &str, wait_selector: Option<&str>) -> crate::Result<String> {
        let page = self.browser.new_page(url).await.map_err(browser_err)?;

        if let Some(selector) = wait_selector {
            wait_for_selector(&page, selector).await;
        }

        page.content().await.map_err(browser_err)
    }

    /// Fetches `url` with a real (headless) browser, waits for the page to
    /// load, and returns the HTML after JavaScript execution.
    pub async fn fetch_rendered_html(&self, url: &str) -> crate::Result<String> {
        self.render(url, None).await
    }

    /// Scrapes `url` after rendering it in headless Chromium, returning the
    /// normalized text of every element matching `css_selector`.
    ///
    /// This is the slow-but-complete path: use `scrape_url` on
    /// [`Scraper`] (or [`scrape_url_auto`](BrowserScraper::scrape_url_auto))
    /// for server-rendered pages.
    ///
    /// # Errors
    ///
    /// * [`ScrapError::InvalidSelector`] — checked before the browser is
    ///   asked to load anything.
    /// * [`ScrapError::Browser`] — browser launch/navigation/rendering
    ///   failures.
    pub async fn scrape_url(&self, url: &str, css_selector: &str) -> crate::Result<Vec<String>> {
        parse_selector(css_selector)?;
        let html = self.render(url, Some(css_selector)).await?;
        parse_html(&html, css_selector)
    }

    /// Best of both worlds: try the fast plain-HTTP path first and only
    /// pay for a headless-browser render when that finds nothing (the
    /// typical signature of a purely client-side rendered page).
    ///
    /// Note the trade-off: a page that legitimately has no element matching
    /// the selector also returns an empty result from the HTTP path, so it
    /// will trigger the (slower) browser fallback before returning empty.
    ///
    /// # Errors
    ///
    /// Same as [`scrape_url`](BrowserScraper::scrape_url), plus
    /// [`ScrapError::Http`] from the initial HTTP attempt.
    pub async fn scrape_url_auto(
        &self,
        url: &str,
        css_selector: &str,
    ) -> crate::Result<Vec<String>> {
        let fast = self.http.scrape_url(url, css_selector).await?;
        if !fast.is_empty() {
            return Ok(fast);
        }
        self.scrape_url(url, css_selector).await
    }
}

impl Drop for BrowserScraper {
    fn drop(&mut self) {
        self.handler_handle.abort();
        // Best effort: also runs after an explicit `close()`, where the
        // directory is already gone and this is a no-op error.
        let _ = std::fs::remove_dir_all(&self.profile_dir);
    }
}

/// Fetches `url` through a one-off headless Chromium and returns the text
/// of every element matching `css_selector`.
///
/// Convenience wrapper around [`BrowserScraper`]: a browser is launched
/// and shut down for this single call. Prefer reusing a `BrowserScraper`
/// when scraping more than one page.
///
/// Requires the `browser` feature and a Chromium/Chrome installation.
///
/// # Example
///
/// ```no_run
/// # async fn run() -> scrappling_rs::Result<()> {
/// let titles = scrappling_rs::scrape_url_rendered(
///     "https://example.com",
///     ".titleline > a",
/// )
/// .await?;
/// # Ok(())
/// # }
/// ```
pub async fn scrape_url_rendered(url: &str, css_selector: &str) -> crate::Result<Vec<String>> {
    parse_selector(css_selector)?;
    let scraper = BrowserScraper::new().await?;
    let result = scraper.scrape_url(url, css_selector).await;
    let _ = scraper.close().await;
    result
}

/// Tries the fast HTTP fetch first and falls back to a headless-browser
/// render when the HTTP result is empty. See
/// [`BrowserScraper::scrape_url_auto`] for the exact semantics.
///
/// Convenience wrapper around [`BrowserScraper`]: a browser is launched
/// and shut down for this single call. Prefer reusing a `BrowserScraper`
/// when scraping more than one page.
///
/// Requires the `browser` feature and a Chromium/Chrome installation.
///
/// # Example
///
/// ```no_run
/// # async fn run() -> scrappling_rs::Result<()> {
/// let titles = scrappling_rs::scrape_url_auto(
///     "https://example.com",
///     ".titleline > a",
/// )
/// .await?;
/// # Ok(())
/// # }
/// ```
pub async fn scrape_url_auto(url: &str, css_selector: &str) -> crate::Result<Vec<String>> {
    parse_selector(css_selector)?;
    let scraper = BrowserScraper::new().await?;
    let result = scraper.scrape_url_auto(url, css_selector).await;
    let _ = scraper.close().await;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScrapError;

    #[tokio::test]
    async fn rendered_invalid_selector_fails_fast_without_launching_a_browser() {
        // Validation happens before any browser work, so this test needs
        // no Chromium installation.
        let err = scrape_url_rendered("https://example.com", "!!!invalid")
            .await
            .unwrap_err();
        assert!(matches!(err, ScrapError::InvalidSelector { .. }));
    }

    #[tokio::test]
    #[ignore = "requires a local Chromium/Chrome installation and network access"]
    async fn rendered_scrape_extracts_text() {
        let scraper = BrowserScraper::new().await.unwrap();
        let out = scraper
            .scrape_url("https://example.com", "title")
            .await
            .unwrap();
        scraper.close().await.unwrap();
        assert_eq!(out, vec!["Example Domain".to_string()]);
    }

    #[tokio::test]
    #[ignore = "requires a local Chromium/Chrome installation and network access"]
    async fn auto_scrape_uses_http_fast_path_when_content_is_server_rendered() {
        let scraper = BrowserScraper::new().await.unwrap();
        let out = scraper
            .scrape_url_auto("https://example.com", "title")
            .await
            .unwrap();
        scraper.close().await.unwrap();
        assert_eq!(out, vec!["Example Domain".to_string()]);
    }
}
