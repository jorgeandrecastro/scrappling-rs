#[derive(PartialEq, Eq, Clone, Copy)]
pub enum ActiveField {
    Url,
    Selector,
    Results,
}

#[derive(PartialEq, Eq)]
pub enum Mode {
    Navigation,
    Editing,
}

pub struct App {
    pub input_url: String,
    pub input_selector: String,
    pub results: Vec<String>,
    pub active_field: ActiveField,
    pub mode: Mode,
    pub status_msg: String,
    pub should_quit: bool,
}

impl App {
    pub fn new() -> Self {
        Self {
            input_url: String::from("https://news.ycombinator.com"),
            input_selector: String::from(".titleline > a"),
            results: Vec::new(),
            active_field: ActiveField::Url,
            mode: Mode::Navigation,
            status_msg: String::from(
                "Ready. ↑↓: Navigate | Enter: Edit | v: Confirm edit | r: Scrape | q: Quit",
            ),
            should_quit: false,
        }
    }

    pub fn next_field(&mut self) {
        self.active_field = match self.active_field {
            ActiveField::Url => ActiveField::Selector,
            ActiveField::Selector => ActiveField::Results,
            ActiveField::Results => ActiveField::Url,
        };
    }

    pub fn prev_field(&mut self) {
        self.active_field = match self.active_field {
            ActiveField::Url => ActiveField::Results,
            ActiveField::Selector => ActiveField::Url,
            ActiveField::Results => ActiveField::Selector,
        };
    }

    pub fn push_char(&mut self, c: char) {
        if self.mode == Mode::Editing {
            match self.active_field {
                ActiveField::Url => self.input_url.push(c),
                ActiveField::Selector => self.input_selector.push(c),
                _ => {}
            }
        }
    }

    pub fn pop_char(&mut self) {
        if self.mode == Mode::Editing {
            match self.active_field {
                ActiveField::Url => {
                    self.input_url.pop();
                }
                ActiveField::Selector => {
                    self.input_selector.pop();
                }
                _ => {}
            }
        }
    }
}
