#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suit {
    Spades,
    Hearts,
    Clubs,
    Diamonds,
}

impl Suit {
    pub fn char(self) -> char {
        match self {
            Suit::Spades => 'S',
            Suit::Hearts => 'H',
            Suit::Clubs => 'C',
            Suit::Diamonds => 'D',
        }
    }

    pub fn is_red(self) -> bool {
        matches!(self, Suit::Hearts | Suit::Diamonds)
    }

    pub fn icon(self) -> char {
        match self {
            Suit::Spades => '♠',
            Suit::Hearts => '♥',
            Suit::Clubs => '♣',
            Suit::Diamonds => '♦',
        }
    }

    pub const ALL: [Suit; 4] = [Suit::Spades, Suit::Hearts, Suit::Clubs, Suit::Diamonds];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    Ace,
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
    Ten,
    Jack,
    Queen,
    King,
}

impl Rank {
    pub fn char(self) -> char {
        use Rank::*;
        match self {
            Ace => 'A',
            Two => '2',
            Three => '3',
            Four => '4',
            Five => '5',
            Six => '6',
            Seven => '7',
            Eight => '8',
            Nine => '9',
            Ten => 'T',
            Jack => 'J',
            Queen => 'Q',
            King => 'K',
        }
    }

    pub fn value(self) -> u8 {
        self as u8 + 1
    }

    pub const ALL: [Rank; 13] = [
        Rank::Ace,
        Rank::Two,
        Rank::Three,
        Rank::Four,
        Rank::Five,
        Rank::Six,
        Rank::Seven,
        Rank::Eight,
        Rank::Nine,
        Rank::Ten,
        Rank::Jack,
        Rank::Queen,
        Rank::King,
    ];
}

/// What can currently be done to a face-down card. Drives which bracket
/// pair it's drawn with: `<>` moveable+flippable, `[]` moveable only,
/// `{}` flippable only, `()` neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    pub rank: Rank,
    pub suit: Suit,
    pub face_up: bool,
    pub moveable: bool,
    pub flippable: bool,
    /// `App::input_count` at the moment this card was last tapped, so
    /// a game can tell "was this tapped by the input that just
    /// happened" (see `Card::just_tapped`) and react however it likes.
    pub tapped_at: Option<u64>,
}

impl Card {
    pub fn new(rank: Rank, suit: Suit) -> Self {
        Card { rank, suit, face_up: false, moveable: true, flippable: true, tapped_at: None }
    }

    pub fn just_tapped(&self, now: u64) -> bool {
        self.tapped_at == Some(now)
    }

    pub fn face_up(mut self) -> Self {
        self.face_up = true;
        self
    }

    pub fn locked(mut self) -> Self {
        self.moveable = false;
        self.flippable = false;
        self
    }

    /// The bracket pair wrapping a card is always a readout of what you
    /// can do to it, face up or down: `<>` moveable+flippable, `[]`
    /// moveable only, `{}` flippable only, `()` neither.
    pub fn bracket(&self) -> (char, char) {
        match (self.moveable, self.flippable) {
            (true, true) => ('<', '>'),
            (true, false) => ('[', ']'),
            (false, true) => ('{', '}'),
            (false, false) => ('(', ')'),
        }
    }

    /// Rank + suit icon, shown only face up -- face down the brackets
    /// alone (no filler) are the whole glyph.
    pub fn content(&self) -> String {
        format!("{}{}", self.rank.char(), self.suit.icon())
    }
}

pub fn standard_deck() -> Vec<Card> {
    let mut cards = Vec::with_capacity(52);
    for &suit in &Suit::ALL {
        for &rank in &Rank::ALL {
            cards.push(Card::new(rank, suit));
        }
    }
    cards
}

pub fn shuffle(cards: &mut [Card]) {
    use rand::seq::SliceRandom;
    cards.shuffle(&mut rand::rng());
}

/// Deals `count` cards off the top of `deck`, for any game that hands
/// out a starting hand.
pub fn deal(deck: &mut Vec<Card>, count: usize) -> Vec<Card> {
    let n = count.min(deck.len());
    deck.drain(0..n).collect()
}

/// Picks a uniformly random item, the building block for any AI that
/// needs to choose among several legal moves.
pub fn choose<T>(items: &[T]) -> Option<&T> {
    use rand::seq::IndexedRandom;
    items.choose(&mut rand::rng())
}
