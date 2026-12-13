mod app;
mod ui;

use app::{ActiveField, App, Mode};
use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::{io, time::Duration};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new();
    // Reuse a single HTTP client across scrapes (connection pooling).
    let scraper = scrappling_rs::Scraper::new();

    async fn run_scrape(app: &mut App, scraper: &scrappling_rs::Scraper) {
        app.status_msg = String::from("⏳ Scraping in progress...");
        match scraper
            .scrape_url(&app.input_url, &app.input_selector)
            .await
        {
            Ok(res) => {
                app.status_msg = format!("✨ Success: {} element(s) found.", res.len());
                app.results = res;
            }
            Err(e) => {
                app.status_msg = format!("❌ Error: {e}");
            }
        }
    }

    loop {
        terminal.draw(|f| ui::draw(f, &app))?;

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                match app.mode {
                    Mode::Navigation => match key.code {
                        KeyCode::Char('q') => app.should_quit = true,
                        KeyCode::Down => app.next_field(),
                        KeyCode::Up => app.prev_field(),
                        KeyCode::Enter => match app.active_field {
                            ActiveField::Url | ActiveField::Selector => {
                                app.mode = Mode::Editing;
                                app.status_msg =
                                    String::from("✏️ Edit mode (press 'v' to confirm)");
                            }
                            ActiveField::Results => {}
                        },
                        KeyCode::Char('r') => {
                            run_scrape(&mut app, &scraper).await;
                        }
                        _ => {}
                    },
                    Mode::Editing => match key.code {
                        KeyCode::Char('v') => {
                            app.mode = Mode::Navigation;
                            app.status_msg =
                                String::from("✅ Edit confirmed. Press 'r' to scrape.");
                        }
                        KeyCode::Char(c) => app.push_char(c),
                        KeyCode::Backspace => app.pop_char(),
                        _ => {}
                    },
                }
            }
        }

        if app.should_quit {
            break;
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    Ok(())
}
