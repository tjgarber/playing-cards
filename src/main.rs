//! Crazy Eights, 4 players, built on the `playing_cards` library: deal
//! 7 cards each, match rank or suit of the discard pile's top card or
//! draw from stock, first empty hand wins. Player 0 is you; 1-3 are
//! simple AI driven by `playing_cards::cards::choose`.
//!
//! Everything in this file is game logic -- starting piles, turn
//! order, legality, and AI. The library's generic `Flip`/`PickupOrDrop`
//! do all the actual card handling: legality lives on the piles
//! themselves (`Pile::accepts`) and on the cards (`moveable`/
//! `flippable`), not in bespoke `Action` impls.

use std::io;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::terminal;

use playing_cards::actions::{self, Action, Flip, PickupOrDrop, Tap};
use playing_cards::app::{App, Mode};

use playing_cards::cards::{self, standard_deck, Card};
use playing_cards::command::{self, Command};

use playing_cards::pile::Pile;
use playing_cards::ui;

const HAND: [usize; 4] = [0, 1, 2, 3];
const STOCK: usize = 4;
const DISCARD: usize = 5;
// Only appear once the game ends (see `on_game_over`), appended after
// everything else, so their indices are fixed from the start.
const PLAY_AGAIN: usize = 6;
const QUIT: usize = 7;
const TICK: Duration = Duration::from_millis(250);

const HELP_TEXT: &str = "\
CRAZY EIGHTS -- how to play

You (\"You\") play against three computer opponents (P1, P2, P3), going \
in turn order You -> P1 -> P2 -> P3 -> You. Everyone starts with a \
7-card hand; the rest of the deck is the Stock, and one card is turned \
up to start the Discard pile.

On your turn, play a card from your hand onto Discard if it matches \
the rank or suit of Discard's current top card, or draw a card from \
Stock if you can't (or don't want to). The first player to empty their \
hand wins.

MOVING THE CURSOR
  h / l    step left / right along the pile under the cursor
  j / k    jump to the pile below / above, same screen column
  w / e    jump to the start / end of the current pile

PLAYING A CARD
  space    tap: on a hand card, plays it onto Discard if legal;
           on Stock's top card, draws it into your hand
  a        pick up the card under the cursor, move to another pile,
           then press a again to drop it there (same effect as
           tapping, just two steps instead of one)
  f        flip a card face up/down, where that's allowed

OTHER KEYS
  t        pause / resume the timer
  q        quit immediately
  :        enter a command (see below), Enter to run it, Esc to cancel

COMMANDS (type : then one of these, then Enter)
  :q  or  :quit              quit
  :new                       start a brand new deal
  :help                      show this help
  :maxcards N                show up to N cards per pile before
                              collapsing the rest into a \"<count>\"
  :timer reset               reset the timer to its starting value
  :timer pause / :timer resume
                              pause or resume the timer
  :timer set MM:SS           set the timer to a specific time

Once someone wins, everyone's hand is revealed and two one-card piles
appear -- Play Again and Quit. Move the cursor onto one (h/j/k/l all
work) and press space to pick it.

Press any key to close this help.";

struct Game {
    app: App,
    current: usize,
    winner: Option<usize>,
}

/// The Discard pile's `accepts` rule: rank or suit must match its
/// current top card. Plain `fn` so it can live on the pile itself.
fn discard_accepts(card: &Card, top: Option<&Card>) -> bool {
    match top {
        Some(t) => card.rank == t.rank || card.suit == t.suit,
        None => true,
    }
}

fn build_game() -> Game {
    let mut deck = standard_deck();
    cards::shuffle(&mut deck);

    let mut piles = Vec::new();
    let names = ["You", "P1", "P2", "P3"];
    for (i, name) in names.iter().enumerate() {
        let hand = cards::deal(&mut deck, 7);
        let hand = if i == 0 {
            hand.into_iter().map(Card::face_up).collect()
        } else {
            // Opponents' hands are just static, face-down piles: the
            // cursor can land on them like anything else, but they
            // carry no moveable/flippable rights, ever.
            hand.into_iter().map(Card::locked).collect()
        };
        piles.push(Pile::with_cards(name, 2 + i as u16, 0, hand));
    }

    // All of the stock is static and face down except its top card,
    // which gets picked up/flipped like any other card -- gated by
    // whose turn it is in `sync_permissions`.
    let stock: Vec<_> = deck.drain(..).map(Card::locked).collect();
    // Not face down -- these cards are face up, just buried. Only the
    // top (what you actually match against) renders normally.
    let mut discard = Pile::new("Discard", 8, 0)
        .accepting(discard_accepts)
        .stacked();
    let mut game = Game {
        app: App::new("crazy eights -- a playing_cards demo", piles),
        current: 0,
        winner: None,
    };
    game.app.piles.push(Pile::with_cards("Stock", 7, 0, stock));
    if let Some(mut first) = game.app.piles[STOCK].cards.pop() {
        first.face_up = true;
        discard.cards.push(first);
    }
    game.app.piles.push(discard);
    game.app.hint = "match rank or suit onto Discard, or pick up Stock's top card".to_string();

    sync_permissions(&mut game);
    game
}

/// Legality and whose-turn-it-is both live on the cards: only your
/// hand and the stock's top card are ever moveable/flippable, and only
/// while it's your turn. Everyone else's cards are permanently locked.
/// Stock's top card is pick-up-able but never flippable in place --
/// you draw it blind, like a real stock, and only see what it is once
/// it's in your hand (where the next sync makes it flippable).
fn sync_permissions(game: &mut Game) {
    let your_turn = game.current == 0;
    for card in game.app.piles[HAND[0]].cards.iter_mut() {
        card.moveable = your_turn;
        card.flippable = your_turn;
    }
    if let Some(top) = game.app.piles[STOCK].cards.last_mut() {
        top.moveable = your_turn;
        top.flippable = false;
    }
}

fn ai_take_turn(game: &mut Game, player: usize) -> String {
    let hand = HAND[player];
    let name = game.app.piles[hand].name.clone();

    let legal: Vec<usize> = {
        let discard = &game.app.piles[DISCARD];
        game.app.piles[hand]
            .cards
            .iter()
            .enumerate()
            .filter(|(_, c)| discard.can_accept(c))
            .map(|(i, _)| i)
            .collect()
    };

    if let Some(&idx) = cards::choose(&legal) {
        let mut card = game.app.piles[hand].cards.remove(idx);
        card.face_up = true;
        game.app.piles[DISCARD].cards.push(card);
        return format!("{name} played {}{}", card.rank.char(), card.suit.icon());
    }

    match game.app.piles[STOCK].cards.pop() {
        Some(card) => {
            game.app.piles[hand].cards.push(card);
            format!("{name} drew a card")
        }
        None => format!("{name}: stock is empty"),
    }
}

fn check_winner(game: &mut Game, player: usize) {
    if game.winner.is_some() {
        return;
    }
    if game.app.piles[HAND[player]].cards.is_empty() {
        let name = game.app.piles[HAND[player]].name.clone();
        game.winner = Some(player);
        game.app.say(format!("{name} wins!"));
        on_game_over(game);
    }
}

/// Once there's a winner: reveal everyone's hand (still static, just
/// no longer hidden), and add two one-card piles that work like big
/// buttons -- tap the card to act on it.
fn on_game_over(game: &mut Game) {
    for &hand in &HAND[1..] {
        for card in game.app.piles[hand].cards.iter_mut() {
            card.face_up = true;
        }
    }

    let mut deck = standard_deck();
    cards::shuffle(&mut deck);
    let play_again_card = deck[0].face_up().locked();
    let quit_card = deck[1].face_up().locked();

    game.app
        .piles
        .push(Pile::with_cards("Play Again", 10, 0, vec![play_again_card]));
    game.app
        .piles
        .push(Pile::with_cards("Quit", 11, 0, vec![quit_card]));
    game.app.cursor = (PLAY_AGAIN, 0);
    game.app.hint = "tap a card: Play Again or Quit".to_string();
}

fn advance_turns(game: &mut Game) {
    let mut log = Vec::new();
    loop {
        game.current = (game.current + 1) % 4;
        if game.current == 0 {
            break;
        }
        log.push(ai_take_turn(game, game.current));
        check_winner(game, game.current);
        if game.winner.is_some() {
            break;
        }
    }
    sync_permissions(game);
    if !log.is_empty() {
        game.app.say(log.join("  |  "));
    }
}

/// Ends your turn once a move has actually completed, regardless of
/// which key drove it (a finished drop, or a tap that auto-played).
/// When play comes back around to you, the cursor starts back on the
/// top of your hand rather than wherever a now-gone card left it.
fn end_human_turn(game: &mut Game) {
    check_winner(game, 0);
    if game.winner.is_none() {
        advance_turns(game);
        if game.current == 0 {
            game.app.cursor.0 = HAND[0];
            game.app.move_line_start();
        }
    }
}

/// Every keypress goes through here. Whatever the action did to the
/// piles -- the "updated state" -- is what decides what happens next:
/// a completed drop (held card -> none) ends your turn and hands
/// control back to the AI; anything else (a flip, a tap, a pickup, a
/// rejected drop) just reports and waits for more input.
fn perform(game: &mut Game, action: &dyn Action) {
    let was_holding = game.app.held.is_some();
    match actions::dispatch(&mut game.app, action) {
        Ok(msg) => {
            game.app.say(msg);
            let completed_drop = was_holding && game.app.held.is_none();
            if completed_drop && game.current == 0 {
                end_human_turn(game);
            }
        }
        Err(msg) => game.app.say(msg),
    }
}

/// The library's `Tap` only timestamps the card; whether a "just
/// tapped" card does anything, and what, is entirely up to us. Here:
/// tapping a hand card quick-plays it onto Discard if legal, and
/// tapping Stock's top card quick-draws it into your hand.
fn space_tap(game: &mut Game) {
    perform(game, &Tap);
    if game.current != 0 || game.winner.is_some() {
        return;
    }
    let (p, c) = game.app.cursor;
    let now = game.app.input_count;
    let Some(card) = game.app.piles[p].cards.get(c).copied() else {
        return;
    };
    if !card.just_tapped(now) || !card.moveable {
        return;
    }

    if p == HAND[0] {
        if !game.app.piles[DISCARD].can_accept(&card) {
            game.app.say(format!(
                "{}{} doesn't match the discard",
                card.rank.char(),
                card.suit.icon()
            ));
            return;
        }
        let mut played = game.app.piles[p].cards.remove(c);
        played.face_up = true;
        game.app.piles[DISCARD].cards.push(played);
        game.app.say(format!(
            "tap-played {}{}",
            played.rank.char(),
            played.suit.icon()
        ));
        end_human_turn(game);
    } else if p == STOCK {
        let drawn = game.app.piles[p].cards.remove(c);
        game.app.piles[HAND[0]].cards.push(drawn);
        game.app.say(format!(
            "tap-drew {}{}",
            drawn.rank.char(),
            drawn.suit.icon()
        ));
        end_human_turn(game);
    }
}

/// Tap's generic `moveable`-ignorant stamping still fires here (the
/// library doesn't care these cards are locked buttons), so we just
/// read which button pile the cursor sits on afterward.
fn game_over_tap(game: &mut Game) {
    let _ = actions::dispatch(&mut game.app, &Tap);
    match game.app.cursor.0 {
        PLAY_AGAIN => *game = build_game(),
        QUIT => game.app.running = false,
        _ => {}
    }
}

fn run_command(game: &mut Game, cmd: &str) {
    match command::parse(&mut game.app, cmd.trim(), HELP_TEXT) {
        Command::Quit => game.app.running = false,
        Command::NewGame => *game = build_game(),
        Command::Handled => {}
        Command::Unknown(other) => game.app.say(format!("unknown command: {other}")),
    }
}

fn handle_key(game: &mut Game, code: KeyCode) {
    if game.app.mode == Mode::Command {
        if let Some(cmd) = game.app.handle_command_key(code) {
            run_command(game, &cmd);
        }
        return;
    }

    // Any other key dismisses the help box without doing anything else.
    if game.app.overlay.is_some() {
        game.app.overlay = None;
        return;
    }

    // Navigation never skips a pile or a card, static or not -- hjkl/
    // W/E are the same generic cursor movement any game gets, game
    // over or not; only what space/a/f do differs once it's over.
    // Exception: Play Again/Quit are one-card piles stacked vertically,
    // so h/l have nothing to do within one -- make them step between
    // the two piles too, same as j/k, so either direction works.
    match code {
        KeyCode::Char('h') | KeyCode::Left if game.winner.is_some() => game.app.move_up(),
        KeyCode::Char('l') | KeyCode::Right if game.winner.is_some() => game.app.move_down(),
        KeyCode::Char('h') | KeyCode::Left => game.app.move_left(),
        KeyCode::Char('l') | KeyCode::Right => game.app.move_right(),
        KeyCode::Char('j') | KeyCode::Down => game.app.move_down(),
        KeyCode::Char('k') | KeyCode::Up => game.app.move_up(),
        KeyCode::Char('w') => game.app.move_line_start(),
        KeyCode::Char('e') => game.app.move_line_end(),
        KeyCode::Char(' ') if game.winner.is_some() => game_over_tap(game),
        KeyCode::Char('a') if game.winner.is_none() => perform(game, &PickupOrDrop),
        KeyCode::Char('f') if game.winner.is_none() => perform(game, &Flip),
        KeyCode::Char(' ') => space_tap(game),
        KeyCode::Char(':') => game.app.mode = Mode::Command,
        _ => {
            game.app.handle_navigation_key(code);
        }
    }
}

fn main() -> io::Result<()> {
    terminal::enable_raw_mode()?;
    crossterm::execute!(
        io::stdout(),
        terminal::EnterAlternateScreen,
        crossterm::cursor::Hide
    )?;

    let mut game = build_game();
    let result = (|| -> io::Result<()> {
        while game.app.running {
            ui::draw(&game.app)?;
            if event::poll(TICK)? {
                if let Event::Key(key) = event::read()? {
                    if key.kind == KeyEventKind::Press {
                        handle_key(&mut game, key.code);
                    }
                }
            }
        }
        Ok(())
    })();

    crossterm::execute!(
        io::stdout(),
        crossterm::cursor::Show,
        terminal::LeaveAlternateScreen
    )?;
    terminal::disable_raw_mode()?;
    result
}
