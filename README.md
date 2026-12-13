# scrappling-rs

A lightweight web scraper in Rust: fetch a page over HTTP and extract the
text of every element matching a CSS selector. It also ships with an
interactive terminal UI (TUI) built on `ratatui`.

## Features

- **Library**: one-call `scrape_url`, a reusable `Scraper` client, and a
  network-free `parse_html` core for testing.
- **Typed errors**: invalid selectors and HTTP failures are reported via
  `ScrapError` instead of stringly-typed `Box<dyn Error>`.
- **Fail-fast validation**: the CSS selector is checked before any network
  request; HTTP 4xx/5xx responses are treated as errors.
- **Clean output**: match text is whitespace-normalized and empty matches
  are skipped.
- **Optional TUI**: the terminal interface is behind the default `tui`
  feature; library-only users can disable default features to skip
  `ratatui`/`crossterm`.

## Installation

### As a library

```toml
[dependencies]
scrappling-rs = "0.1"
```

Library-only (no TUI dependencies):

```toml
[dependencies]
scrappling-rs = { version = "0.1", default-features = false }
```

### As a terminal app

```sh
cargo install scrappling-rs
scrappling-rs
```

## Library usage

```rust,no_run
# async fn run() -> scrappling_rs::Result<()> {
let titles = scrappling_rs::scrape_url(
    "https://news.ycombinator.com",
    ".titleline > a",
)
.await?;

for title in &titles {
    println!("{title}");
}
# Ok(())
# }
```

Scraping several pages? Reuse one `Scraper` so the HTTP client and its
connection pool are built only once:

```rust,no_run
# async fn run() -> scrappling_rs::Result<()> {
let scraper = scrappling_rs::Scraper::new();

let a = scraper.scrape_url("https://example.com/a", "h1").await?;
let b = scraper.scrape_url("https://example.com/b", "h2").await?;
# Ok(())
# }
```

Already have the HTML? `parse_html` does the extraction offline:

```rust
let html = "<a class='title'>Hello</a> <a class='title'>World</a>";
let titles = scrappling_rs::parse_html(html, ".title").unwrap();
assert_eq!(titles, vec!["Hello".to_string(), "World".to_string()]);
```

## Terminal UI

Run the binary and drive it from the keyboard:

| Key      | Action                                  |
|----------|-----------------------------------------|
| `↑` / `↓`| Move between URL / selector / results   |
| `Enter`  | Edit the selected field                 |
| `v`      | Confirm the edit                        |
| `Backspace` | Delete a character while editing     |
| `r`      | Scrape the URL with the given selector  |
| `q`      | Quit                                    |

## Error handling

```rust,no_run
# async fn run() {
match scrappling_rs::scrape_url("https://example.com", "!!!bad").await {
    Ok(results) => println!("{} matches", results.len()),
    Err(scrappling_rs::ScrapError::InvalidSelector { selector, message }) => {
        eprintln!("bad selector {selector:?}: {message}");
    }
    Err(scrappling_rs::ScrapError::Http(e)) => {
        eprintln!("request failed: {e}");
    }
}
# }
```

## License

Licensed under either of

- MIT license ([LICENSE-MIT](LICENSE-MIT) or
  <http://opensource.org/licenses/MIT>)
- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)

at your option.
