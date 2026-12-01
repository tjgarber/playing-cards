use std::io::{self, Write};

use crossterm::cursor::MoveTo;
use crossterm::style::{Attribute, Color, Print, ResetColor, SetAttribute, SetBackgroundColor, SetForegroundColor};
use crossterm::terminal::{Clear, ClearType};
use crossterm::{queue, terminal};

use crate::app::{App, Mode, COMMAND_HELP, KEYBIND_LEGEND};
use crate::cards::Card;
use crate::pile::Pile;

const CARD_SLOT: u16 = 5; // "<::>" / " 4♥ " plus one trailing gap
const DIM: Color = Color::DarkGrey;
const STATUS_BG: Color = Color::AnsiValue(237);

pub fn draw(app: &App) -> io::Result<()> {
    let mut out = io::stdout();
    let (cols, rows) = terminal::size()?;

    // Redrawing every tick, so clear only the line we're about to
    // repaint rather than the whole screen -- a full-screen clear each
    // frame is what was causing the visible blink.
    queue!(out, MoveTo(0, 0), Clear(ClearType::CurrentLine))?;
    queue!(out, SetAttribute(Attribute::Bold), SetAttribute(Attribute::Underlined), Print(&app.title), SetAttribute(Attribute::Reset))?;

    for (pi, pile) in app.piles.iter().enumerate() {
        draw_pile(&mut out, app, pi, pile, cols)?;
    }

    draw_overlay(&mut out, app, rows.saturating_sub(2), cols)?;
    draw_status_row(&mut out, app, rows.saturating_sub(2), cols)?;
    draw_command_row(&mut out, app, rows.saturating_sub(1), cols)?;

    out.flush()
}

const OVERLAY_MAX_HEIGHT: u16 = 8;

/// A boxed paragraph (e.g. help text) floating right above the status
/// bar. The reserved band above the status bar is cleared every frame
/// regardless, so a box that was showing and just got dismissed
/// doesn't leave a ghost behind.
fn draw_overlay(out: &mut impl Write, app: &App, status_row: u16, cols: u16) -> io::Result<()> {
    let top = status_row.saturating_sub(OVERLAY_MAX_HEIGHT);
    for r in top..status_row {
        queue!(out, MoveTo(0, r), Clear(ClearType::CurrentLine))?;
    }

    let Some(text) = &app.overlay else {
        return Ok(());
    };

    let inner_width = (cols as usize).saturating_sub(4).clamp(10, 70);
    let lines = wrap_text(text, inner_width);
    let content_width = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let box_width = (content_width + 4) as u16;
    let box_height = lines.len() as u16 + 2;
    let start_row = status_row.saturating_sub(box_height);
    let start_col = cols.saturating_sub(box_width) / 2;

    queue!(out, MoveTo(start_col, start_row), Print(format!("┌{}┐", "─".repeat(content_width + 2))))?;
    for (i, line) in lines.iter().enumerate() {
        let padded = format!("{:<width$}", line, width = content_width);
        queue!(out, MoveTo(start_col, start_row + 1 + i as u16), Print(format!("│ {padded} │")))?;
    }
    queue!(out, MoveTo(start_col, start_row + box_height - 1), Print(format!("└{}┘", "─".repeat(content_width + 2))))
}

fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if current.is_empty() {
            current.push_str(word);
        } else if current.chars().count() + 1 + word.chars().count() <= width {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(std::mem::take(&mut current));
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn draw_status_row(out: &mut impl Write, app: &App, row: u16, cols: u16) -> io::Result<()> {
    queue!(out, MoveTo(0, row), SetBackgroundColor(STATUS_BG), Print(" ".repeat(cols as usize)), MoveTo(0, row))?;

    if app.mode == Mode::Command {
        queue!(out, SetForegroundColor(Color::Grey), Print(COMMAND_HELP), SetForegroundColor(Color::Reset))?;
    } else {
        let actions = app.available_actions();
        if !actions.is_empty() {
            queue!(out, SetForegroundColor(Color::Reset), Print("["))?;
            for (i, action) in actions.iter().enumerate() {
                if i > 0 {
                    queue!(out, SetForegroundColor(Color::Reset), Print(" "))?;
                }
                queue!(out, SetForegroundColor(action_color(action)), SetAttribute(Attribute::Bold), Print(action), SetAttribute(Attribute::Reset), SetBackgroundColor(STATUS_BG))?;
            }
            queue!(out, SetForegroundColor(Color::Reset), Print("]  "))?;
        }
        if !app.hint.is_empty() {
            queue!(out, SetForegroundColor(Color::Yellow), Print(&app.hint), SetForegroundColor(Color::Reset))?;
        }
    }

    let timer_text = app.timer.format();
    let timer_col = cols.saturating_sub(timer_text.len() as u16);
    queue!(out, MoveTo(timer_col, row), SetForegroundColor(Color::Yellow), SetAttribute(Attribute::Bold))?;
    queue!(out, Print(timer_text), SetAttribute(Attribute::Reset), ResetColor)
}

fn action_color(action: &str) -> Color {
    match action {
        "FLIP" => Color::Magenta,
        "MOVE" => Color::Cyan,
        "DROP" => Color::Yellow,
        "TAP" => Color::Blue,
        _ => Color::White,
    }
}

/// On the bottom row, printing even one character past the terminal
/// width wraps onto a nonexistent next line -- which scrolls the
/// *entire screen* up by one row. Left unchecked, a long message (e.g.
/// an error after the legend) does this every single frame, stacking
/// copies of the whole UI up the scrollback. So: always clip to width.
fn clipped(s: &str, cols: u16) -> &str {
    match s.char_indices().nth(cols as usize) {
        Some((byte_idx, _)) => &s[..byte_idx],
        None => s,
    }
}

fn draw_command_row(out: &mut impl Write, app: &App, row: u16, cols: u16) -> io::Result<()> {
    queue!(out, MoveTo(0, row), Clear(ClearType::CurrentLine))?;
    match app.mode {
        Mode::Command => {
            let text = format!(":{}", app.command_buf);
            queue!(out, SetAttribute(Attribute::Bold), Print(clipped(&text, cols)), SetAttribute(Attribute::Reset))
        }
        Mode::Normal => {
            let mut text = KEYBIND_LEGEND.to_string();
            if !app.message.is_empty() && app.message != "ready" {
                text.push_str("  --  ");
                text.push_str(&app.message);
            }
            queue!(out, SetForegroundColor(DIM), Print(clipped(&text, cols)), ResetColor)
        }
    }
}

fn draw_pile(out: &mut impl Write, app: &App, pi: usize, pile: &Pile, term_cols: u16) -> io::Result<()> {
    let label = format!("{:>width$}", pile.name, width = app.gutter_width as usize);
    queue!(
        out,
        MoveTo(pile.col, pile.row),
        Clear(ClearType::CurrentLine),
        SetForegroundColor(Color::Cyan),
        SetAttribute(Attribute::Bold),
        Print(label),
        SetAttribute(Attribute::Reset),
        ResetColor,
        Print(" │ "),
    )?;

    let cards_col = pile.col + app.gutter_width + 3;
    let max_visible = pile.max_visible.unwrap_or(app.max_visible);
    let visible = pile.cards.len().min(max_visible);
    let holding = app.held.is_some();

    // The top of the pile (highest index -- where draw/push act) is
    // drawn leftmost, so the row reads like a pile seen from above.
    for (vis_i, card) in pile.cards.iter().rev().take(visible).enumerate() {
        let actual_i = pile.cards.len() - 1 - vis_i;
        let col = cards_col + (vis_i as u16) * CARD_SLOT;
        let selected = app.cursor == (pi, actual_i);
        queue!(out, MoveTo(col, pile.row))?;
        if pile.show_only_top && vis_i > 0 {
            draw_covered(out, selected, holding)?;
        } else {
            draw_card(out, card, selected, holding)?;
        }
    }

    if pile.cards.is_empty() && app.cursor.0 == pi {
        let style = if holding { SetBackgroundColor(Color::Yellow) } else { SetBackgroundColor(Color::DarkGrey) };
        queue!(out, MoveTo(cards_col, pile.row), SetForegroundColor(Color::Black), style, Print(" .. "), SetAttribute(Attribute::Reset), ResetColor)?;
    }

    let mut next_col = cards_col + (visible as u16) * CARD_SLOT;
    if pile.cards.len() > max_visible {
        queue!(out, MoveTo(next_col, pile.row), SetForegroundColor(DIM), Print("..."), ResetColor)?;
        next_col += 4;
    }

    if pile.cards.len() > max_visible || next_col > term_cols {
        let count_text = format!("<{}>", pile.cards.len());
        let margin_col = term_cols.saturating_sub(count_text.len() as u16 + 1);
        queue!(out, MoveTo(margin_col, pile.row), SetForegroundColor(DIM), Print(count_text), ResetColor)?;
    }

    Ok(())
}

/// A card buried under the top of a `Pile::stacked()` pile: not face
/// down (its data is untouched), just visually out of play.
fn draw_covered(out: &mut impl Write, selected: bool, holding: bool) -> io::Result<()> {
    if selected && holding {
        queue!(out, SetBackgroundColor(Color::Yellow), SetForegroundColor(Color::Black))?;
    } else if selected {
        queue!(out, SetAttribute(Attribute::Reverse), SetForegroundColor(DIM))?;
    } else {
        queue!(out, SetForegroundColor(DIM))?;
    }
    queue!(out, Print(" ## "))?;
    queue!(out, SetAttribute(Attribute::Reset), ResetColor)
}

fn draw_card(out: &mut impl Write, card: &Card, selected: bool, holding: bool) -> io::Result<()> {
    let full_rights = card.moveable && card.flippable;

    // Face down (identity hidden) desaturates all the way to grey; a
    // locked-but-visible face-up card keeps a muted hint of its red/
    // white suit color instead of collapsing to that same flat grey.
    let (text, color) = if card.face_up {
        let (full, muted) = if card.suit.is_red() { (Color::Red, Color::DarkRed) } else { (Color::White, Color::Grey) };
        (format!(" {} ", card.content()), if full_rights { full } else { muted })
    } else {
        let (open, close) = card.bracket();
        (format!(" {}{} ", open, close), DIM)
    };

    if selected && holding {
        queue!(out, SetBackgroundColor(Color::Yellow), SetForegroundColor(Color::Black))?;
    } else if selected {
        queue!(out, SetAttribute(Attribute::Reverse), SetForegroundColor(color))?;
    } else {
        queue!(out, SetForegroundColor(color))?;
    }
    if card.face_up && full_rights {
        queue!(out, SetAttribute(Attribute::Bold))?;
    }
    queue!(out, Print(text))?;
    queue!(out, SetAttribute(Attribute::Reset), ResetColor)
}
