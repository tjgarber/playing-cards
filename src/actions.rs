use crate::app::App;

/// Something a keybind or `:command` can do to the game state. Games
/// add their own actions (deal, bet, discard...) by implementing this.
pub trait Action {
    fn apply(&self, app: &mut App) -> Result<String, String>;
}

/// The one door every action should go through: it stamps
/// `App::input_count` so `Card::tapped_at` / `Card::just_tapped` mean
/// something, then runs the action. Games dispatch through this
/// instead of calling `apply` directly.
pub fn dispatch(app: &mut App, action: &dyn Action) -> Result<String, String> {
    app.input_count += 1;
    action.apply(app)
}

pub struct Flip;

impl Action for Flip {
    fn apply(&self, app: &mut App) -> Result<String, String> {
        let (p, c) = app.cursor;
        let pile = &mut app.piles[p];
        let card = pile.cards.get_mut(c).ok_or("no card here")?;
        if !card.flippable {
            return Err("that card can't be flipped".to_string());
        }
        card.face_up = !card.face_up;
        Ok(format!("flipped {}{}", card.rank.char(), card.suit.char()))
    }
}

/// Space bar: tap a card. The library only stamps `tapped_at`; what a
/// "just tapped" card then does (play it, slap a pile...) is entirely
/// up to the game -- see `Card::just_tapped`.
pub struct Tap;

impl Action for Tap {
    fn apply(&self, app: &mut App) -> Result<String, String> {
        let now = app.input_count;
        let (p, c) = app.cursor;
        let card = app.piles[p].cards.get_mut(c).ok_or("no card here")?;
        card.tapped_at = Some(now);
        Ok(format!("tapped {}{}", card.rank.char(), card.suit.char()))
    }
}

/// First press picks the card up, second press drops it onto the pile
/// under the cursor -- if that pile's `accepts` rule allows it. A
/// rejected drop hands the card straight back to the player (still
/// held) instead of losing it, so they can try somewhere else.
pub struct PickupOrDrop;

impl Action for PickupOrDrop {
    fn apply(&self, app: &mut App) -> Result<String, String> {
        match app.held.take() {
            None => {
                let (p, c) = app.cursor;
                let pile = &mut app.piles[p];
                if c >= pile.cards.len() {
                    return Err("no card here".to_string());
                }
                if !pile.cards[c].moveable {
                    return Err("that card can't be moved".to_string());
                }
                let card = pile.cards.remove(c);
                let msg = format!("picked up {}{}", card.rank.char(), card.suit.char());
                app.held = Some((p, card));
                // The pile just shrank by one; without this the cursor
                // is left one past its new end, matches no card, and
                // the highlight (and the empty-pile ".." marker) both
                // just vanish.
                app.cursor.1 = app.piles[p].last_index();
                Ok(msg)
            }
            Some((from, card)) => {
                let (p, _) = app.cursor;
                if !app.piles[p].can_accept(&card) {
                    let name = app.piles[p].name.clone();
                    let rejected = format!("{}{} doesn't belong on {}", card.rank.char(), card.suit.char(), name);
                    app.held = Some((from, card));
                    return Err(rejected);
                }
                let msg = format!(
                    "moved {}{} from {} to {}",
                    card.rank.char(),
                    card.suit.char(),
                    app.piles[from].name,
                    app.piles[p].name
                );
                app.piles[p].cards.push(card);
                app.cursor.1 = app.piles[p].last_index();
                Ok(msg)
            }
        }
    }
}
