use crossterm::event::KeyCode;

use crate::cards::Card;
use crate::pile::Pile;
use crate::timer::Timer;

#[derive(PartialEq, Eq)]
pub enum Mode {
    Normal,
    Command,
}

/// Where the cursor sits: which pile, and which card slot inside it.
pub type Cursor = (usize, usize);

/// The controls the framework itself wires up, shown in the command
/// bar whenever the player isn't typing a `:command`.
pub const KEYBIND_LEGEND: &str = "[hjkl] move  [w/e] line start/end  [f] flip  [a] pick up/drop  [space] tap  [t] timer  [:] command";

/// Shown in the status bar while a `:command` is being typed.
pub const COMMAND_HELP: &str = ":q  :new  :help  :maxcards N  :timer reset|pause|resume|set MM:SS";

pub const DEFAULT_MAX_VISIBLE: usize = 13;
pub const DEFAULT_GUTTER_WIDTH: u16 = 10;

pub struct App {
    pub title: String,
    pub piles: Vec<Pile>,
    pub cursor: Cursor,
    pub held: Option<(usize, Card)>,
    pub mode: Mode,
    pub command_buf: String,
    pub message: String,
    /// Stage-of-the-game hint, e.g. "y to fold  u to check". Games set
    /// this themselves -- the library never writes to it.
    pub hint: String,
    /// A paragraph to box up right above the status bar, e.g. help
    /// text -- set it to show the box, and clear it on the next
    /// keypress (the library just renders it, it doesn't dismiss it).
    pub overlay: Option<String>,
    pub timer: Timer,
    pub max_visible: usize,
    /// Width of the pile-name label column. A game with longer pile
    /// names sets this wider; the library just renders whatever it is.
    pub gutter_width: u16,
    /// Bumped once per dispatched action (see `actions::dispatch`) --
    /// the clock `Card::tapped_at` is measured against.
    pub input_count: u64,
    /// Screen column (0 = leftmost/top of the pile) h/l/W/E last moved
    /// to, kept around so J/K land on the same visual column in the
    /// next pile instead of drifting. A *column*, not a raw index,
    /// because piles render top-first and differ in length: index 6
    /// means something different in a 7-card hand than in a 23-card
    /// stock, but "7th card from the left" means the same thing in
    /// both. Only h/l/W/E update it; J/K just read it.
    desired_col: usize,
    pub running: bool,
}

impl App {
    pub fn new(title: &str, piles: Vec<Pile>) -> Self {
        App {
            title: title.to_string(),
            piles,
            cursor: (0, 0),
            held: None,
            mode: Mode::Normal,
            command_buf: String::new(),
            message: "ready".to_string(),
            hint: String::new(),
            overlay: None,
            timer: Timer::new(),
            max_visible: DEFAULT_MAX_VISIBLE,
            gutter_width: DEFAULT_GUTTER_WIDTH,
            input_count: 0,
            desired_col: 0,
            running: true,
        }
    }

    pub fn cursor_pile(&self) -> &Pile {
        &self.piles[self.cursor.0]
    }

    pub fn cursor_card(&self) -> Option<&Card> {
        self.cursor_pile().cards.get(self.cursor.1)
    }

    // The pile's top card renders at the left (see `ui::draw_pile`), so
    // moving on screen toward the left means walking UP toward the
    // last index, and toward the right means walking DOWN toward 0.

    pub fn move_left(&mut self) {
        let (p, c) = self.cursor;
        let max = self.piles[p].last_index();
        if c < max {
            self.cursor.1 = c + 1;
        }
        self.sync_desired_col();
    }

    pub fn move_right(&mut self) {
        let (_, c) = self.cursor;
        if c > 0 {
            self.cursor.1 = c - 1;
        }
        self.sync_desired_col();
    }

    pub fn move_line_start(&mut self) {
        let p = self.cursor.0;
        self.cursor.1 = self.piles[p].last_index();
        self.sync_desired_col();
    }

    pub fn move_line_end(&mut self) {
        self.cursor.1 = 0;
        self.sync_desired_col();
    }

    fn sync_desired_col(&mut self) {
        let (p, c) = self.cursor;
        self.desired_col = self.piles[p].last_index() - c;
    }

    pub fn move_up(&mut self) {
        self.move_pile(-1);
    }

    pub fn move_down(&mut self) {
        self.move_pile(1);
    }

    /// Jumps straight to the adjacent pile -- never skipping one, full
    /// or empty -- and lands on the same screen column (`desired_col`),
    /// clamped if that pile isn't as wide. `desired_col` itself is
    /// untouched, so passing through a narrow pile and back out to a
    /// wider one returns you to where you actually were.
    fn move_pile(&mut self, delta: isize) {
        let (p, _) = self.cursor;
        let new_p = p as isize + delta;
        if new_p < 0 || new_p as usize >= self.piles.len() {
            return;
        }
        let new_p = new_p as usize;
        let max = self.piles[new_p].last_index();
        let col = self.desired_col.min(max);
        self.cursor = (new_p, max - col);
    }

    pub fn say(&mut self, message: impl Into<String>) {
        self.message = message.into();
    }

    /// What the base actions (flip/pick up/drop/tap) would currently do
    /// to the card under the cursor -- purely derived from card flags
    /// and held state, so it's automatic for every game built on this.
    pub fn available_actions(&self) -> Vec<&'static str> {
        if self.held.is_some() {
            return vec!["DROP"];
        }
        let Some(card) = self.cursor_card() else {
            return Vec::new();
        };
        let mut actions = Vec::new();
        if card.flippable {
            actions.push("FLIP");
        }
        if card.moveable {
            actions.push("MOVE");
        }
        actions.push("TAP");
        actions
    }

    /// Movement, timer-toggle, and quit -- the keys every game built on
    /// this framework gets for free, regardless of its own rules.
    /// Games handle their own keys first and fall back to this for
    /// anything left over; returns `false` for a key it doesn't know,
    /// so the caller can decide what (if anything) to do with it.
    pub fn handle_navigation_key(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Char('h') => self.move_left(),
            KeyCode::Char('l') => self.move_right(),
            KeyCode::Char('j') => self.move_down(),
            KeyCode::Char('k') => self.move_up(),
            KeyCode::Char('w') => self.move_line_start(),
            KeyCode::Char('e') => self.move_line_end(),
            KeyCode::Char('t') => self.timer.toggle(),
            KeyCode::Char('q') => self.running = false,
            _ => return false,
        }
        true
    }

    /// Handles a keypress while `mode == Mode::Command`: edits
    /// `command_buf` in place. Returns the finished command text once
    /// Enter is pressed (buffer already drained, mode already reset to
    /// `Normal`) for the game to parse; `None` otherwise, including
    /// after Esc cancels the command.
    pub fn handle_command_key(&mut self, code: KeyCode) -> Option<String> {
        match code {
            KeyCode::Enter => {
                self.mode = Mode::Normal;
                Some(std::mem::take(&mut self.command_buf))
            }
            KeyCode::Esc => {
                self.command_buf.clear();
                self.mode = Mode::Normal;
                None
            }
            KeyCode::Backspace => {
                self.command_buf.pop();
                None
            }
            KeyCode::Char(c) => {
                self.command_buf.push(c);
                None
            }
            _ => None,
        }
    }
}
