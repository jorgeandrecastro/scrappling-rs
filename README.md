# scrappling-rs

[![Crates.io](https://img.shields.io/crates/v/scrappling-rs.svg)](https://crates.io/crates/scrappling-rs)
[![Docs.rs](https://docs.rs/scrappling-rs/badge.svg)](https://docs.rs/scrappling-rs)
[![License](https://img.shields.io/crates/l/scrappling-rs.svg)](https://crates.io/crates/scrappling-rs)
[![MSRV](https://img.shields.io/badge/MSRV-1.85+-blue)](https://www.rust-lang.org)

A lightweight web scraper in Rust: fetch a page over HTTP and extract the
text of every element matching a CSS selector — plus an optional terminal UI.

## Quick start

```toml
[dependencies]
scrappling-rs = "0.1"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

```rust
#[tokio::main]
async fn main() -> scrappling_rs::Result<()> {
    let titles = scrappling_rs::scrape_url(
        "https://news.ycombinator.com",
        ".titleline > a",
    )
    .await?;

    for title in &titles {
        println!("{title}");
    }
    Ok(())
}
```

## Installation

As a library (TUI included by default):

```toml
[dependencies]
scrappling-rs = "0.1"
```

Library only, without the `ratatui`/`crossterm` dependencies:

```toml
[dependencies]
scrappling-rs = { version = "0.1", default-features = false }
```

As a terminal app:

```sh
cargo install scrappling-rs
scrappling-rs
```

## Examples

### Scrape several pages with one client

Reuse a `Scraper` instead of `scrape_url` when fetching multiple pages:
the HTTP client and its connection pool are built only once.

```rust
#[tokio::main]
async fn main() -> scrappling_rs::Result<()> {
    let scraper = scrappling_rs::Scraper::new();

    let headings = scraper.scrape_url("https://example.com", "h1").await?;
    for heading in &headings {
        println!("{heading}");
    }
    Ok(())
}
```

### Custom user agent

```rust
let scraper = scrappling_rs::Scraper::with_user_agent("MyBot/1.0")?;
```

### Parse HTML you already have (no network)

```rust
let html = "<a class='title'>Hello</a> <a class='title'>World</a>";
let titles = scrappling_rs::parse_html(html, ".title").unwrap();
assert_eq!(titles, vec!["Hello".to_string(), "World".to_string()]);
```

## API reference

Full documentation: <https://docs.rs/scrappling-rs>

### Free functions

| Function | Signature | Description |
|---|---|---|
| `scrape_url` | `async fn scrape_url(url: &str, css_selector: &str) -> Result<Vec<String>>` | Fetch `url`, return the text of every element matching `css_selector`. Builds a one-off `Scraper`. |
| `parse_html` | `fn parse_html(html: &str, css_selector: &str) -> Result<Vec<String>>` | Extract matching text from an HTML string. No network access. |

### `Scraper`

A reusable client holding a configured HTTP client (default user agent,
30 s timeout). Cloneable, and implements `Default`.

| Method | Signature | Description |
|---|---|---|
| `Scraper::new` | `fn new() -> Self` | Default client. Panics if TLS setup fails — use `try_new` to handle it. |
| `Scraper::try_new` | `fn try_new() -> Result<Self>` | Default client, returning client-construction errors. |
| `Scraper::with_user_agent` | `fn with_user_agent(user_agent: impl Into<String>) -> Result<Self>` | Client with a custom `User-Agent` header. |
| `scraper.scrape_url` | `async fn scrape_url(&self, url: &str, css_selector: &str) -> Result<Vec<String>>` | Fetch a URL and extract matching text. |
| `scraper.parse_html` | `fn parse_html(&self, html: &str, css_selector: &str) -> Result<Vec<String>>` | Same as the free `parse_html` function. |

### Constants

| Constant | Type | Value |
|---|---|---|
| `DEFAULT_USER_AGENT` | `&str` | Browser-like Firefox user agent sent by default |
| `DEFAULT_TIMEOUT` | `Duration` | `30s` request timeout |

### Types and errors

| Type | Description |
|---|---|
| `Result<T>` | Alias for `std::result::Result<T, ScrapError>` |
| `ScrapError::InvalidSelector { selector, message }` | The CSS selector could not be parsed. Checked **before** any network request. `selector` is the offending input, `message` the parser diagnostic. |
| `ScrapError::Http(reqwest::Error)` | Network failure, timeout, invalid URL, body decoding, or a non-success HTTP status (4xx/5xx). |

```rust
match scraper.scrape_url("https://example.com", "!!!bad").await {
    Ok(results) => println!("{} matches", results.len()),
    Err(scrappling_rs::ScrapError::InvalidSelector { selector, message }) => {
        eprintln!("bad selector {selector:?}: {message}");
    }
    Err(scrappling_rs::ScrapError::Http(e)) => {
        eprintln!("request failed: {e}");
    }
}
```

### Feature flags

| Feature | Default | Description |
|---|---|---|
| `tui` | ✅ | Builds the terminal UI binary (`ratatui` + `crossterm` + `tokio`). Disable with `default-features = false` for library-only use. |

### Behavior notes

- Returned text is whitespace-normalized (runs of whitespace collapse to a
  single space, ends trimmed); nested elements' text is joined.
- Elements whose text is empty after normalization are skipped.
- No matches returns an empty `Vec`, not an error.

## Terminal UI

Run `scrappling-rs`, then drive it from the keyboard:

| Key | Action |
|---|---|
| `↑` / `↓` | Move between URL / selector / results |
| `Enter` | Edit the selected field |
| `v` | Confirm the edit |
| `Backspace` | Delete a character while editing |
| `r` | Scrape the URL with the given selector |
| `q` | Quit |

## License

Licensed under either of

- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)
- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)

at your option.
