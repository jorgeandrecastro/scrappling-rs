use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, List, ListItem, Paragraph},
};

use crate::app::{ActiveField, App, Mode};

pub fn draw(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // URL
            Constraint::Length(3), // CSS selector
            Constraint::Min(6),    // Results
            Constraint::Length(3), // Status bar
        ])
        .split(f.area());

    let get_style = |field: ActiveField| {
        if app.active_field == field {
            if app.mode == Mode::Editing {
                Style::default()
                    .fg(Color::LightGreen)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            }
        } else {
            Style::default().fg(Color::DarkGray)
        }
    };

    // URL widget
    let url_block = Paragraph::new(app.input_url.as_str())
        .block(Block::default().borders(Borders::ALL).title(" 🌐 URL "))
        .style(get_style(ActiveField::Url));
    f.render_widget(url_block, chunks[0]);

    // CSS selector widget
    let selector_block = Paragraph::new(app.input_selector.as_str())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" 🔍 CSS Selector "),
        )
        .style(get_style(ActiveField::Selector));
    f.render_widget(selector_block, chunks[1]);

    // Results widget
    let items: Vec<ListItem> = app
        .results
        .iter()
        .map(|r| ListItem::new(format!(" • {r}")).style(Style::default().fg(Color::White)))
        .collect();

    let results_title = format!(" 📦 Results ({}) ", app.results.len());
    let results_list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(results_title))
        .style(get_style(ActiveField::Results));
    f.render_widget(results_list, chunks[2]);

    // Shortcuts / status bar
    let shortcuts = " ↑↓: Navigate | ⏎ Enter: Edit | v: Confirm edit | r: Scrape | q: Quit ";
    let status_block = Paragraph::new(app.status_msg.as_str())
        .block(Block::default().borders(Borders::ALL).title(shortcuts))
        .style(Style::default().fg(Color::Gray));
    f.render_widget(status_block, chunks[3]);
}
