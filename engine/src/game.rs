//! The rules of one match, without clocks, connections or names.
use crate::cards::{Card, Suit, deck};
use serde::{Deserialize, Serialize};

pub const SEATS: usize = 4;
pub const ROUNDS: usize = 19;

/// Cards per player: 3, 4 … 11, 12, 11 … 4, 3.
pub fn cards_in_round(round: usize) -> usize {
    if round < 10 { round + 3 } else { 21 - round }
}

/// Ten points plus two per announced trick, or minus two per trick missed by.
pub fn points(bid: usize, won: usize) -> i32 {
    if bid == won {
        10 + 2 * bid as i32
    } else {
        -2 * bid.abs_diff(won) as i32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Bidding,
    Playing,
    /// The fourth card lies on the table until `advance` clears it.
    TrickEnd,
    /// The round is scored. `advance` deals the next one.
    RoundEnd,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Played {
    pub seat: usize,
    pub card: Card,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SeatResult {
    pub bid: usize,
    pub won: usize,
    pub points: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RoundResult {
    pub cards: usize,
    pub dealer: usize,
    pub trump: Suit,
    pub seats: [SeatResult; SEATS],
}

/// What a seat can do on its turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Move {
    Bid(usize),
    Play(Card),
}

#[derive(Clone, Debug)]
pub struct Game {
    pub phase: Phase,
    pub round: usize,
    pub dealer: usize,
    pub turn: usize,
    pub trump_card: Card,
    pub hands: [Vec<Card>; SEATS],
    pub bids: [Option<usize>; SEATS],
    pub won: [usize; SEATS],
    /// Cards on the table, in playing order.
    pub trick: Vec<Played>,
    pub last_trick: Vec<Played>,
    /// All cards played this round and by whom. Bots may remember them as people do.
    pub played: Vec<Played>,
    /// Seats that played another suit and so cannot hold a trump.
    pub out_of_trump: [bool; SEATS],
    pub history: Vec<RoundResult>,
    rng: fastrand::Rng,
}

impl Game {
    pub fn new(mut rng: fastrand::Rng) -> Self {
        let dealer = rng.usize(..SEATS);
        let mut game = Self {
            phase: Phase::Bidding,
            round: 0,
            dealer,
            turn: 0,
            trump_card: deck()[0],
            hands: Default::default(),
            bids: [None; SEATS],
            won: [0; SEATS],
            trick: Vec::new(),
            last_trick: Vec::new(),
            played: Vec::new(),
            out_of_trump: [false; SEATS],
            history: Vec::new(),
            rng,
        };
        game.deal();
        game
    }

    fn deal(&mut self) {
        let mut cards = deck();
        self.rng.shuffle(&mut cards);
        let count = self.cards();
        for hand in &mut self.hands {
            *hand = cards.split_off(cards.len() - count);
        }
        // Four hands of twelve leave four cards, so there is always one to turn.
        self.trump_card = cards[0];
        let trump = self.trump();
        for hand in &mut self.hands {
            hand.sort_by_key(|card| std::cmp::Reverse((card.suit == trump, card.suit, card.rank)));
        }
        self.phase = Phase::Bidding;
        self.turn = (self.dealer + 1) % SEATS;
        self.bids = [None; SEATS];
        self.won = [0; SEATS];
        self.trick.clear();
        self.last_trick.clear();
        self.played.clear();
        self.out_of_trump = [false; SEATS];
    }

    pub fn cards(&self) -> usize {
        cards_in_round(self.round)
    }

    pub fn trump(&self) -> Suit {
        self.trump_card.suit
    }

    /// The one number the dealer may not announce, if there is one.
    pub fn forbidden_bid(&self) -> Option<usize> {
        if self.phase != Phase::Bidding || self.turn != self.dealer {
            return None;
        }
        self.cards()
            .checked_sub(self.bids.iter().flatten().sum::<usize>())
    }

    pub fn bid(&mut self, seat: usize, bid: usize) -> Result<(), &'static str> {
        if self.phase != Phase::Bidding || self.turn != seat {
            return Err("It is not your turn to announce.");
        }
        if bid > self.cards() {
            return Err("There are not that many tricks.");
        }
        if self.forbidden_bid() == Some(bid) {
            return Err("The announced tricks may not add up to the number of cards.");
        }
        self.bids[seat] = Some(bid);
        self.turn = (seat + 1) % SEATS;
        if seat == self.dealer {
            self.phase = Phase::Playing;
        }
        Ok(())
    }

    pub fn act(&mut self, action: Move) -> Result<(), &'static str> {
        match action {
            Move::Bid(bid) => self.bid(self.turn, bid),
            Move::Play(card) => self.play(self.turn, card),
        }
    }

    /// While a hand holds trumps, only those may be played.
    pub fn legal(&self, seat: usize) -> Vec<Card> {
        legal_cards(&self.hands[seat], self.trump())
    }

    pub fn play(&mut self, seat: usize, card: Card) -> Result<(), &'static str> {
        if self.phase != Phase::Playing || self.turn != seat {
            return Err("It is not your turn to play.");
        }
        if !self.hands[seat].contains(&card) {
            return Err("You do not hold that card.");
        }
        if !self.legal(seat).contains(&card) {
            return Err("You must play a trump while you have one.");
        }
        self.hands[seat].retain(|held| *held != card);
        self.out_of_trump[seat] |= card.suit != self.trump();
        self.played.push(Played { seat, card });
        self.trick.push(Played { seat, card });
        self.turn = (seat + 1) % SEATS;
        if self.trick.len() == SEATS
            && let Some(winner) = self.trick_winner()
        {
            self.won[winner] += 1;
            self.turn = winner;
            self.phase = Phase::TrickEnd;
        }
        Ok(())
    }

    pub fn trick_winner(&self) -> Option<usize> {
        let trump = self.trump();
        self.trick
            .iter()
            .max_by_key(|played| played.card.strength(trump))
            .map(|played| played.seat)
    }

    /// Moves on from a finished trick or round.
    pub fn advance(&mut self) {
        match self.phase {
            Phase::TrickEnd => {
                self.last_trick = std::mem::take(&mut self.trick);
                if self.hands.iter().all(Vec::is_empty) {
                    self.score();
                } else {
                    self.phase = Phase::Playing;
                }
            }
            Phase::RoundEnd => {
                self.round += 1;
                self.dealer = (self.dealer + 1) % SEATS;
                self.deal();
            }
            _ => {}
        }
    }

    fn score(&mut self) {
        let seats = std::array::from_fn(|seat| {
            let (bid, won) = (self.bids[seat].unwrap_or(0), self.won[seat]);
            SeatResult {
                bid,
                won,
                points: points(bid, won),
            }
        });
        self.history.push(RoundResult {
            cards: self.cards(),
            dealer: self.dealer,
            trump: self.trump(),
            seats,
        });
        self.phase = if self.round + 1 == ROUNDS {
            Phase::GameOver
        } else {
            Phase::RoundEnd
        };
    }

    pub fn scores(&self) -> [i32; SEATS] {
        std::array::from_fn(|seat| self.history.iter().map(|r| r.seats[seat].points).sum())
    }
}

pub fn legal_cards(hand: &[Card], trump: Suit) -> Vec<Card> {
    let trumps: Vec<_> = hand.iter().copied().filter(|c| c.suit == trump).collect();
    if trumps.is_empty() {
        hand.to_vec()
    } else {
        trumps
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::Suit::*;

    fn card(suit: Suit, rank: u8) -> Card {
        Card { suit, rank }
    }

    /// A one-trick position with seat 0 to lead.
    fn trick(trump: Suit, cards: [Card; 4]) -> usize {
        let mut game = Game::new(fastrand::Rng::with_seed(1));
        game.trump_card = card(trump, 2);
        game.hands = cards.map(|c| vec![c]);
        game.phase = Phase::Playing;
        game.turn = 0;
        for (seat, c) in cards.into_iter().enumerate() {
            game.play(seat, c).expect("legal card");
        }
        game.trick_winner().expect("complete trick")
    }

    #[test]
    fn rounds_go_up_to_twelve_and_back() {
        let cards: Vec<_> = (0..ROUNDS).map(cards_in_round).collect();
        assert_eq!(
            cards,
            [3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3]
        );
    }

    #[test]
    fn scores_follow_the_rule_sheet() {
        assert_eq!(points(0, 0), 10);
        assert_eq!(points(3, 3), 16);
        assert_eq!(points(3, 1), -4);
        assert_eq!(points(0, 2), -4);
    }

    #[test]
    fn trick_winners_follow_the_rule_sheet() {
        // Any trump beats an ace, and the highest trump wins.
        let cards = [
            card(Clubs, 14),
            card(Hearts, 3),
            card(Spades, 13),
            card(Hearts, 10),
        ];
        assert_eq!(trick(Hearts, cards), 3);
        // Equal ranks: clubs, spades, hearts, diamonds.
        let kings = [
            card(Diamonds, 13),
            card(Spades, 10),
            card(Clubs, 13),
            card(Spades, 12),
        ];
        assert_eq!(trick(Hearts, kings), 2);
        let queens = [
            card(Diamonds, 12),
            card(Hearts, 12),
            card(Spades, 12),
            card(Hearts, 4),
        ];
        assert_eq!(trick(Clubs, queens), 2);
        // The suit that was led does not matter.
        let mixed = [
            card(Clubs, 9),
            card(Diamonds, 11),
            card(Spades, 4),
            card(Clubs, 10),
        ];
        assert_eq!(trick(Hearts, mixed), 1);
    }

    #[test]
    fn trumps_must_be_played_first_but_need_not_beat() {
        let mut game = Game::new(fastrand::Rng::with_seed(1));
        game.trump_card = card(Hearts, 2);
        game.hands[0] = vec![card(Hearts, 14), card(Hearts, 3), card(Clubs, 14)];
        game.phase = Phase::Playing;
        game.turn = 0;
        assert!(game.play(0, card(Clubs, 14)).is_err());
        assert_eq!(game.legal(0), [card(Hearts, 14), card(Hearts, 3)]);
        assert!(game.play(0, card(Hearts, 3)).is_ok());
    }

    #[test]
    fn only_the_dealer_is_barred_from_an_even_total() {
        let mut game = Game::new(fastrand::Rng::with_seed(2));
        let first = (game.dealer + 1) % SEATS;
        assert!(game.bid(game.dealer, 0).is_err());
        assert!(game.bid(first, 4).is_err());
        for offset in 0..3 {
            assert_eq!(game.forbidden_bid(), None);
            game.bid((first + offset) % SEATS, 1).expect("free bid");
        }
        assert_eq!(game.forbidden_bid(), Some(0));
        assert!(game.bid(game.dealer, 0).is_err());
        game.bid(game.dealer, 1).expect("allowed bid");
        assert_eq!(game.phase, Phase::Playing);
        assert_eq!(game.turn, first);
    }

    #[test]
    fn an_overbid_round_leaves_the_dealer_free() {
        let mut game = Game::new(fastrand::Rng::with_seed(3));
        for _ in 0..3 {
            game.bid(game.turn, 2).expect("free bid");
        }
        assert_eq!(game.forbidden_bid(), None);
        game.bid(game.dealer, 0).expect("free bid");
    }
}
