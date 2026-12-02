//! Parsing for `:command` input that every game built on this
//! framework shares -- `:q`, `:new`, `:help`, `:maxcards`, `:timer`.
//! A game's own commands (if any) show up as `Command::Unknown` for it
//! to handle itself.

use crate::app::App;
use crate::timer;

/// What a `:command` turned out to mean. `Handled` covers anything
/// this module did entirely on its own (set an overlay, adjust the
/// timer, say a usage message); `Quit` and `NewGame` are handed back
/// because only the game knows how to rebuild itself or tear down.
pub enum Command {
    Quit,
    NewGame,
    Handled,
    Unknown(String),
}

/// Parses and (where possible) applies one command line. `help_text`
/// is the game's own help overlay, shown by `:help`.
pub fn parse(app: &mut App, cmd: &str, help_text: &str) -> Command {
    let mut words = cmd.split_whitespace();
    match words.next().unwrap_or("") {
        "q" | "quit" => Command::Quit,
        "new" => Command::NewGame,
        "help" => {
            app.overlay = Some(help_text.to_string());
            Command::Handled
        }
        "maxcards" => {
            match words.next().and_then(|w| w.parse::<usize>().ok()) {
                Some(n) if n > 0 => {
                    app.max_visible = n;
                    app.say(format!("showing up to {n} cards per pile"));
                }
                _ => app.say("usage: :maxcards N"),
            }
            Command::Handled
        }
        "timer" => {
            match words.next() {
                Some("reset") => {
                    app.timer.reset();
                    app.say("timer reset");
                }
                Some("pause") => {
                    app.timer.pause();
                    app.say("timer paused");
                }
                Some("resume") => {
                    app.timer.resume();
                    app.say("timer resumed");
                }
                Some("set") => match words.next().and_then(timer::parse_duration) {
                    Some(d) => {
                        app.timer.set(d);
                        app.say("timer set");
                    }
                    None => app.say("usage: :timer set MM:SS"),
                },
                _ => app.say("usage: :timer reset|pause|resume|set MM:SS"),
            }
            Command::Handled
        }
        "" => Command::Handled,
        other => Command::Unknown(other.to_string()),
    }
}
