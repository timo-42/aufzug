//! What evolution shapes: a small network that values cards and announcements,
//! and a fast simulator of one round in which it plays.
//!
//! Cards are numbered by strength for the current trump: 0 is the weakest card,
//! 39 to 51 are the trumps. The rules then no longer depend on the suit, and a
//! hand is a set of bits.
use crate::cards::{Card, SUITS, Suit};
use crate::game::{SEATS, points};

pub const TRUMPS: u64 = ((1 << 13) - 1) << 39;
pub const ALL: u64 = (1 << 52) - 1;

const STATE: usize = 11;
const CARD: usize = 10;
const HIDDEN: usize = 16;
const BID: usize = 13;
const BID_HIDDEN: usize = 8;
const CARD_GENES: usize = HIDDEN * (STATE + CARD) + HIDDEN + CARD;
/// The announcement part ends with the logarithm of its usual error.
pub const GENES: usize = CARD_GENES + BID_HIDDEN * BID + BID_HIDDEN + BID;

pub fn index(card: Card, trump: Suit) -> u8 {
    if card.suit == trump {
        return 39 + card.rank - 2;
    }
    let suit = SUITS
        .iter()
        .filter(|s| **s != trump && **s < card.suit)
        .count();
    (card.rank - 2) * 3 + suit as u8
}

/// The card with this number, the reverse of `index`.
pub fn card_at(index: u8, trump: Suit) -> Card {
    if index >= 39 {
        return Card {
            suit: trump,
            rank: index - 39 + 2,
        };
    }
    let others = SUITS.iter().filter(|suit| **suit != trump);
    let suit = others.copied().nth(usize::from(index % 3)).unwrap_or(trump);
    Card {
        suit,
        rank: index / 3 + 2,
    }
}

pub fn legal(hand: u64) -> u64 {
    if hand & TRUMPS != 0 {
        hand & TRUMPS
    } else {
        hand
    }
}

pub fn bits(mut set: u64) -> impl Iterator<Item = u8> {
    std::iter::from_fn(move || {
        (set != 0).then(|| {
            let bit = set.trailing_zeros() as u8;
            set &= set - 1;
            bit
        })
    })
}

/// One round in play. `seen` holds the turned-up card and all cards played.
#[derive(Clone, Copy, Debug)]
pub struct Round {
    pub hands: [u64; SEATS],
    pub seen: u64,
    /// Cards each seat played.
    pub played: [u64; SEATS],
    /// The seat that announced and led first.
    pub first: usize,
    pub bids: [i8; SEATS],
    pub won: [i8; SEATS],
    pub turn: usize,
    /// Cards on the table, the strongest of them and who played it.
    pub on_table: usize,
    pub best: i8,
    pub best_seat: usize,
    /// Seats that played another suit and so hold no trump.
    pub void: [bool; SEATS],
}

/// Something that can value cards and hands at a glance.
pub trait Mind {
    /// The value of every distinct card. Values are only comparable with each other.
    fn values(&self, round: &Round, look: impl FnMut(u8, f32));

    /// A closer look at the same, for real decisions.
    fn judge(&self, round: &Round, look: impl FnMut(u8, f32)) {
        self.values(round, look);
    }

    /// A closer look at announcements, given who announced what before.
    fn judge_bids(
        &self,
        round: &Round,
        trump_card: u8,
        place: usize,
        bids: &[u8],
        mut look: impl FnMut(u8, f32),
    ) {
        let sum = (0..place)
            .map(|p| i32::from(round.bids[(round.first + p) % SEATS]))
            .sum();
        let wish = self.expect(round.hands[round.turn], trump_card, place, sum);
        for bid in bids {
            look(*bid, -3.0 * (f32::from(*bid) - wish).powi(2));
        }
    }

    /// How unpredictably this one plays, in points, if that is known.
    fn slip(&self) -> Option<f32> {
        None
    }

    /// The number of tricks a hand should make, before rounding.
    /// `place` counts the seats that announced before and `sum` their tricks.
    fn expect(&self, hand: u64, trump_card: u8, place: usize, sum: i32) -> f32;

    fn card(&self, round: &Round) -> u8 {
        let options = round.distinct();
        if options & (options - 1) == 0 {
            return options.trailing_zeros() as u8;
        }
        let (mut best, mut best_value) = (0, f32::MIN);
        self.values(round, |card, value| {
            if value > best_value {
                (best, best_value) = (card, value);
            }
        });
        best
    }

    fn bid(&self, hand: u64, trump_card: u8, place: usize, sum: i32) -> i8 {
        let cards = hand.count_ones() as i32;
        let expected = self.expect(hand, trump_card, place, sum);
        nearest(expected, cards, (place == SEATS - 1).then_some(cards - sum))
    }
}

impl Round {
    /// The allowed cards of the seat to move, without those that are as good as
    /// the next lower one: nothing that others may hold lies between them.
    pub fn distinct(&self) -> u64 {
        let hand = self.hands[self.turn];
        let mut between = ALL & !hand & !self.seen;
        if self.best >= 0 {
            between |= 1 << self.best;
        }
        let mut distinct = 0;
        let mut last = 0u64;
        for card in bits(legal(hand)) {
            let below = (1u64 << card) - 1;
            if last == 0 || between & below & !(last - 1) != 0 {
                distinct |= 1 << card;
            }
            last = 1 << card;
        }
        distinct
    }

    pub fn play(&mut self, card: u8) {
        let seat = self.turn;
        self.hands[seat] &= !(1 << card);
        self.void[seat] |= card < 39;
        self.seen |= 1 << card;
        self.played[seat] |= 1 << card;
        if card as i8 > self.best {
            self.best = card as i8;
            self.best_seat = seat;
        }
        self.on_table += 1;
        self.turn = (seat + 1) % SEATS;
        if self.on_table == SEATS {
            self.won[self.best_seat] += 1;
            self.turn = self.best_seat;
            self.on_table = 0;
            self.best = -1;
        }
    }

    pub fn finish(&mut self, brains: [&impl Mind; SEATS]) {
        while self.hands[self.turn] != 0 {
            let card = brains[self.turn].card(self);
            self.play(card);
        }
    }

    pub fn points(&self) -> [i32; SEATS] {
        std::array::from_fn(|s| points(self.bids[s] as usize, self.won[s] as usize))
    }
}

#[derive(Clone, Debug)]
pub struct Brain {
    pub genes: Vec<f32>,
}

fn dot<const N: usize>(weights: &[f32], input: &[f32; N]) -> f32 {
    weights.iter().zip(input).map(|(w, x)| w * x).sum()
}

impl Brain {
    pub fn new(genes: Vec<f32>) -> Self {
        assert_eq!(genes.len(), GENES);
        Self { genes }
    }

    pub fn from_bytes(bytes: &[u8]) -> Self {
        let genes = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b));
        Self::new(genes.collect())
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.genes.iter().flat_map(|g| g.to_le_bytes()).collect()
    }

    fn value(&self, base: &[f32; HIDDEN], input: &[f32; CARD]) -> f32 {
        let weights = &self.genes[HIDDEN * STATE..];
        let out = &self.genes[HIDDEN * (STATE + CARD)..CARD_GENES];
        let mut value = dot(&out[HIDDEN..], input);
        for h in 0..HIDDEN {
            let sum = base[h] + dot(&weights[h * CARD..], input);
            value += out[h] * sum.max(0.1 * sum);
        }
        value
    }
}

impl Mind for Brain {
    fn values(&self, round: &Round, mut look: impl FnMut(u8, f32)) {
        let seat = round.turn;
        let hand = round.hands[seat];
        let left = hand.count_ones() as f32;
        let unseen = ALL & !hand & !round.seen;
        let hidden = unseen.count_ones() as f32;
        let need = f32::from(round.bids[seat] - round.won[seat]);
        let followers = SEATS - 1 - round.on_table;
        let mut wanted = 0.0;
        let mut hungry = 0.0;
        for other in (1..SEATS).map(|o| (seat + o) % SEATS) {
            let need = f32::from((round.bids[other] - round.won[other]).max(0));
            wanted += need;
            // The seats after this one in the current trick.
            if (other + SEATS - seat) % SEATS <= followers && need > 0.0 {
                hungry += 1.0;
            }
        }
        let best_need = if round.on_table == 0 {
            0.0
        } else {
            f32::from(round.bids[round.best_seat] - round.won[round.best_seat])
        };
        let state: [f32; STATE] = [
            1.0,
            need.clamp(-3.0, 6.0) / 3.0,
            (need / left).clamp(-1.0, 1.5),
            f32::from(need <= 0.0),
            (wanted + need.max(0.0) - left) / left.max(3.0),
            followers as f32 / 3.0,
            hungry / 3.0,
            f32::from(best_need > 0.0),
            f32::from(round.on_table > 0 && best_need <= 0.0),
            (unseen & TRUMPS).count_ones() as f32 / 13.0,
            left / 12.0,
        ];
        let mut base = [0.0f32; HIDDEN];
        for (h, value) in base.iter_mut().enumerate() {
            *value = dot(&self.genes[h * STATE..], &state);
        }
        // How likely each card is to be the highest of four, if it leads.
        let mut chance = [0.0f32; 52];
        let mut future = 0.0;
        for card in bits(hand) {
            let higher = (unseen >> card).count_ones() as f32;
            let one = 1.0 - higher / hidden.max(1.0);
            chance[card as usize] = one;
            future += one * one * one;
        }
        for card in bits(round.distinct()) {
            let one = chance[card as usize];
            let beats = card as i8 > round.best;
            let mut take = f32::from(beats);
            for _ in 0..followers {
                take *= one;
            }
            let rest = future - one * one * one;
            let after = need - take - rest;
            let input: [f32; CARD] = [
                take,
                f32::from(beats),
                one,
                one * one * one,
                after.clamp(-3.0, 3.0) / 3.0,
                (after.abs()).min(3.0) / 3.0,
                (hand & ((1 << card) - 1)).count_ones() as f32 / left,
                (hand >> card).count_ones() as f32 / left,
                f32::from(card >= 39),
                f32::from(card) / 51.0,
            ];
            look(card, self.value(&base, &input));
        }
    }

    fn expect(&self, hand: u64, trump_card: u8, place: usize, sum: i32) -> f32 {
        let cards = hand.count_ones() as f32;
        let unseen = ALL & !hand & !(1 << trump_card);
        let hidden = unseen.count_ones() as f32;
        let (mut p1, mut p3, mut p8, mut t1, mut t3) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for card in bits(hand) {
            let one = 1.0 - (unseen >> card).count_ones() as f32 / hidden;
            let cube = one * one * one;
            if card >= 39 {
                t1 += one;
                t3 += cube;
            } else {
                p1 += one;
                p3 += cube;
                p8 += cube * cube * one * one;
            }
        }
        let trumps = (hand & TRUMPS).count_ones() as f32;
        let even = cards / 4.0;
        let input: [f32; BID] = [
            1.0,
            p1 / 4.0,
            p3 / 4.0,
            p8 / 4.0,
            t1 / 4.0,
            t3 / 4.0,
            trumps / 4.0,
            trumps / cards,
            cards / 12.0,
            f32::from(trumps == 0.0),
            place as f32 / 3.0,
            (sum as f32 - even * place as f32) / 4.0,
            f32::from(trump_card - 39) / 12.0,
        ];
        let genes = &self.genes[CARD_GENES..];
        let out = &genes[BID_HIDDEN * BID..];
        // Evolution starts near the plain count of likely tricks.
        let mut value = p8 + t3 + dot(&out[BID_HIDDEN..], &input);
        for h in 0..BID_HIDDEN {
            let sum = dot(&genes[h * BID..], &input);
            value += out[h] * sum.max(0.1 * sum);
        }
        value.clamp(0.0, cards)
    }
}

/// The allowed announcement closest to a wish.
pub fn nearest(wish: f32, cards: i32, forbidden: Option<i32>) -> i8 {
    (0..=cards)
        .filter(|bid| forbidden != Some(*bid))
        .min_by(|a, b| {
            (*a as f32 - wish)
                .abs()
                .total_cmp(&(*b as f32 - wish).abs())
        })
        .unwrap_or(0) as i8
}

/// Deals a round. Seat `first` announces and leads first.
pub fn deal(cards: usize, first: usize, rng: &mut fastrand::Rng) -> (Round, u8) {
    let trump_card = 39 + rng.u8(..13);
    let mut free = ALL & !(1 << trump_card);
    let hands = std::array::from_fn(|_| draw(&mut free, ALL, cards, rng));
    let round = Round {
        hands,
        seen: 1 << trump_card,
        played: [0; SEATS],
        first,
        bids: [0; SEATS],
        won: [0; SEATS],
        turn: first,
        on_table: 0,
        best: -1,
        best_seat: 0,
        void: [false; SEATS],
    };
    (round, trump_card)
}

/// Takes random cards out of `free`, only from `allowed`.
pub fn draw(free: &mut u64, allowed: u64, count: usize, rng: &mut fastrand::Rng) -> u64 {
    let mut hand = 0;
    let mut choice = *free & allowed;
    for _ in 0..count {
        let size = choice.count_ones();
        if size == 0 {
            break;
        }
        let mut rest = choice;
        for _ in 0..rng.u32(..size) {
            rest &= rest - 1;
        }
        let card = rest & rest.wrapping_neg();
        hand |= card;
        choice &= !card;
    }
    *free &= !hand;
    hand
}

/// Plays a whole dealt round by instinct alone.
pub fn play_round(mut round: Round, trump_card: u8, brains: [&Brain; SEATS]) -> [i32; SEATS] {
    let first = round.turn;
    let mut sum = 0;
    for place in 0..SEATS {
        let seat = (first + place) % SEATS;
        round.bids[seat] = brains[seat].bid(round.hands[seat], trump_card, place, sum);
        sum += i32::from(round.bids[seat]);
    }
    round.finish(brains);
    round.points()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::deck;

    #[test]
    fn numbers_follow_the_strength_of_the_cards() {
        for trump in SUITS {
            let mut cards = deck();
            cards.sort_by_key(|card| card.strength(trump));
            let numbers: Vec<_> = cards.iter().map(|card| index(*card, trump)).collect();
            assert_eq!(numbers, (0..52).collect::<Vec<u8>>());
            assert!(
                cards
                    .iter()
                    .all(|card| card_at(index(*card, trump), trump) == *card)
            );
        }
    }
}
