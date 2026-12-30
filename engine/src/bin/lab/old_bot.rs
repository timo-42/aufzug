//! The bot before evolution, kept as the yardstick for the laboratory.
//! Bot decisions. A bot knows what a person in its seat knows: its own hand,
//! the turned-up card, the announcements and the cards played so far. It
//! imagines many possible hands for the others and plays each one to the end.
use aufzug::cards::{Card, Suit, deck};
use aufzug::game::{Game, Phase, Played, SEATS, legal_cards, points};

const SAMPLES: usize = 160;

/// Everything about the round that the seat can see.
#[derive(Clone, Debug)]
pub struct View {
    seat: usize,
    hand: Vec<Card>,
    trump_card: Card,
    dealer: usize,
    cards: usize,
    bids: [Option<usize>; SEATS],
    won: [usize; SEATS],
    trick: Vec<Played>,
    played: Vec<Card>,
    out_of_trump: [bool; SEATS],
    forbidden_bid: Option<usize>,
}

impl View {
    pub fn new(game: &Game, seat: usize) -> Self {
        Self {
            seat,
            hand: game.hands[seat].clone(),
            trump_card: game.trump_card,
            dealer: game.dealer,
            cards: game.cards(),
            bids: game.bids,
            won: game.won,
            trick: game.trick.clone(),
            played: game.played.iter().map(|p| p.card).collect(),
            out_of_trump: game.out_of_trump,
            forbidden_bid: game.forbidden_bid(),
        }
    }

    /// Hands that fit everything the seat has seen.
    fn imagine(&self, rng: &mut fastrand::Rng) -> [Vec<Card>; SEATS] {
        let trump = self.trump_card.suit;
        let mut unseen = deck();
        unseen.retain(|card| {
            *card != self.trump_card && !self.hand.contains(card) && !self.played.contains(card)
        });
        rng.shuffle(&mut unseen);
        let mut hands: [Vec<Card>; SEATS] = Default::default();
        hands[self.seat] = self.hand.clone();
        let cards_played = self.played.len() - self.trick.len();
        let full = self.cards - cards_played / SEATS;
        // Seats without trumps choose first, so the rest always works out.
        let mut order: Vec<_> = (0..SEATS).filter(|seat| *seat != self.seat).collect();
        order.sort_by_key(|seat| !self.out_of_trump[*seat]);
        for seat in order {
            let count = full - usize::from(self.trick.iter().any(|p| p.seat == seat));
            let mut index = 0;
            while hands[seat].len() < count && index < unseen.len() {
                if self.out_of_trump[seat] && unseen[index].suit == trump {
                    index += 1;
                } else {
                    hands[seat].push(unseen.swap_remove(index));
                }
            }
        }
        hands
    }
}

/// Plays towards an exact number of tricks with simple card sense.
fn sensible_card(hand: &[Card], trump: Suit, trick: &[Played], wants_trick: bool) -> Option<Card> {
    let mut legal = legal_cards(hand, trump);
    legal.sort_by_key(|card| card.strength(trump));
    let best = trick.iter().map(|p| p.card.strength(trump)).max();
    let beats = |card: &Card| best.is_none_or(|best| card.strength(trump) > best);
    let last = trick.len() == SEATS - 1;
    if wants_trick {
        let cheapest_winner = legal.iter().copied().find(beats);
        match cheapest_winner {
            Some(card) if last => Some(card),
            Some(_) => legal.last().copied(),
            None => legal.first().copied(),
        }
    } else {
        let safe = legal.iter().rev().copied().find(|card| !beats(card));
        safe.or_else(|| {
            if last {
                legal.last().copied()
            } else {
                legal.first().copied()
            }
        })
    }
}

/// Finishes the round and returns the tricks of every seat.
fn play_out(
    mut hands: [Vec<Card>; SEATS],
    mut trick: Vec<Played>,
    mut won: [usize; SEATS],
    mut turn: usize,
    trump: Suit,
    targets: [usize; SEATS],
) -> [usize; SEATS] {
    loop {
        if trick.len() == SEATS {
            if let Some(best) = trick.iter().max_by_key(|p| p.card.strength(trump)) {
                turn = best.seat;
                won[turn] += 1;
            }
            trick.clear();
        }
        let wants_trick = won[turn] < targets[turn];
        let Some(card) = sensible_card(&hands[turn], trump, &trick, wants_trick) else {
            return won;
        };
        hands[turn].retain(|held| *held != card);
        trick.push(Played { seat: turn, card });
        turn = (turn + 1) % SEATS;
    }
}

/// A quick guess of the tricks in a hand, for seats that did not announce yet.
fn estimate(hand: &[Card], trump: Suit) -> usize {
    let expected: f32 = hand
        .iter()
        .map(|card| {
            let height = f32::from(card.rank - 2) / 12.0;
            if card.suit == trump {
                0.3 + 0.6 * height
            } else {
                0.6 * height * height * height
            }
        })
        .sum();
    expected.round() as usize
}

pub fn choose_bid(view: &View, rng: &mut fastrand::Rng) -> usize {
    let trump = view.trump_card.suit;
    let mut totals = vec![0i32; view.cards + 1];
    for _ in 0..SAMPLES {
        let hands = view.imagine(rng);
        let mut targets: [usize; SEATS] = std::array::from_fn(|seat| {
            view.bids[seat].unwrap_or_else(|| estimate(&hands[seat], trump))
        });
        for (bid, total) in totals.iter_mut().enumerate() {
            targets[view.seat] = bid;
            let leader = (view.dealer + 1) % SEATS;
            let won = play_out(hands.clone(), Vec::new(), view.won, leader, trump, targets);
            *total += points(bid, won[view.seat]);
        }
    }
    (0..=view.cards)
        .filter(|bid| view.forbidden_bid != Some(*bid))
        .max_by_key(|bid| totals[*bid])
        .unwrap_or(0)
}

pub fn choose_card(view: &View, rng: &mut fastrand::Rng) -> Option<Card> {
    let trump = view.trump_card.suit;
    let legal = legal_cards(&view.hand, trump);
    if legal.len() < 2 {
        return legal.first().copied();
    }
    let targets = view.bids.map(|bid| bid.unwrap_or(0));
    let mut totals = vec![0i32; legal.len()];
    for _ in 0..SAMPLES {
        let hands = view.imagine(rng);
        for (card, total) in legal.iter().zip(&mut totals) {
            let mut hands = hands.clone();
            hands[view.seat].retain(|held| held != card);
            let mut trick = view.trick.clone();
            trick.push(Played {
                seat: view.seat,
                card: *card,
            });
            let next = (view.seat + 1) % SEATS;
            let won = play_out(hands, trick, view.won, next, trump, targets);
            *total += points(targets[view.seat], won[view.seat]);
        }
    }
    let best = (0..legal.len()).max_by_key(|index| totals[*index])?;
    Some(legal[best])
}

/// Announces or plays for the seat whose turn it is.
pub fn act(game: &mut Game, rng: &mut fastrand::Rng) {
    let seat = game.turn;
    let view = View::new(game, seat);
    let result = match game.phase {
        Phase::Bidding => game.bid(seat, choose_bid(&view, rng)),
        Phase::Playing => match choose_card(&view, rng) {
            Some(card) => game.play(seat, card),
            None => Ok(()),
        },
        _ => Ok(()),
    };
    debug_assert_eq!(result, Ok(()));
}
