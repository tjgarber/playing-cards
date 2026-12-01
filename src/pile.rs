use crate::cards::Card;

/// Whether `card` may be placed on this pile, given its current top
/// card (`None` if empty). Plain `fn` pointers, not closures, so a
/// game's rule can be `.accepting(fn_name)` without the pile needing
/// to borrow or own game state.
pub type AcceptRule = fn(&Card, Option<&Card>) -> bool;

/// A row of cards somewhere on screen: a hand, a stock, a discard pile,
/// a foundation, whatever a given game needs. Games compose these, and
/// also encode here what's allowed to happen to them: `accepts` says
/// what can be dropped on the pile; the cards themselves say (via
/// `moveable`/`flippable`) what can be picked up or flipped. Generic
/// actions consult both, so a game rarely needs its own `Action` impl.
pub struct Pile {
    pub name: String,
    pub row: u16,
    pub col: u16,
    pub cards: Vec<Card>,
    /// Overrides `App::max_visible` for just this pile.
    pub max_visible: Option<usize>,
    pub accepts: Option<AcceptRule>,
    /// If set, only the top card renders normally; everything beneath
    /// it draws as an anonymous covered placeholder (not the face-down
    /// brackets -- these cards aren't face down, just buried in a pile
    /// where only the top matters, e.g. a discard pile).
    pub show_only_top: bool,
}

impl Pile {
    pub fn new(name: &str, row: u16, col: u16) -> Self {
        Pile { name: name.to_string(), row, col, cards: Vec::new(), max_visible: None, accepts: None, show_only_top: false }
    }

    pub fn with_cards(name: &str, row: u16, col: u16, cards: Vec<Card>) -> Self {
        Pile { name: name.to_string(), row, col, cards, max_visible: None, accepts: None, show_only_top: false }
    }

    pub fn capped(mut self, max_visible: usize) -> Self {
        self.max_visible = Some(max_visible);
        self
    }

    pub fn accepting(mut self, rule: AcceptRule) -> Self {
        self.accepts = Some(rule);
        self
    }

    pub fn stacked(mut self) -> Self {
        self.show_only_top = true;
        self
    }

    /// Would `card` be a legal drop onto this pile right now? With no
    /// rule set, anything goes (e.g. a plain hand or waste pile).
    pub fn can_accept(&self, card: &Card) -> bool {
        match self.accepts {
            Some(rule) => rule(card, self.top()),
            None => true,
        }
    }

    pub fn top(&self) -> Option<&Card> {
        self.cards.last()
    }

    pub fn top_mut(&mut self) -> Option<&mut Card> {
        self.cards.last_mut()
    }

    pub fn last_index(&self) -> usize {
        self.cards.len().saturating_sub(1)
    }
}
