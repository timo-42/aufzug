use serde::{Deserialize, Serialize};

/// Ordered from the lowest to the highest suit for ties without a trump.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Suit {
    Diamonds,
    Hearts,
    Spades,
    Clubs,
}

pub const SUITS: [Suit; 4] = [Suit::Diamonds, Suit::Hearts, Suit::Spades, Suit::Clubs];

/// Ranks run from 2 to 14, where 11 is the jack and 14 the ace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Card {
    pub suit: Suit,
    pub rank: u8,
}

impl Card {
    /// The highest strength on the table wins the trick. Every card has a
    /// different strength, and the suit that was led does not matter.
    pub fn strength(self, trump: Suit) -> u8 {
        let trump_bonus = if self.suit == trump { 100 } else { 0 };
        trump_bonus + self.rank * 4 + self.suit as u8
    }
}

pub fn deck() -> Vec<Card> {
    SUITS
        .into_iter()
        .flat_map(|suit| (2..=14).map(move |rank| Card { suit, rank }))
        .collect()
}
