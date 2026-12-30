//! The network of the strongest bot. It sees more than the evolved brain and is
//! taught by the search in `bot`, which in turn thinks with it.
use crate::brain::{ALL, Mind, Round, TRUMPS, bits, legal};
use crate::game::SEATS;

/// Numbers about the table, then a count of the own cards of every rank.
const PLAIN: usize = 34;
/// Ranks of trumps and of other cards, by how many unseen cards are higher.
const TRUMP_RANKS: usize = 12;
const RANKS: usize = TRUMP_RANKS + 22;
pub const STATE: usize = PLAIN + RANKS;
/// What only the careful network sees: the cards that every seat played, its own
/// hand and the unseen cards by rank, and the announcements by place.
pub const HISTORY: usize = 5 * 26 + SEATS + 3 * 2;
pub const CARD: usize = 18;
pub const BID: usize = 18;
pub const BIDS: usize = 64;
pub const BID_HIDDEN: usize = 16;
/// The share of the weights that value cards: inputs to the first layer, first
/// to second layer with its offsets, output. Weights are stored input by input,
/// so that sums run over whole layers.
pub const fn play_genes(state: usize, wide: usize, deep: usize) -> usize {
    wide * (state + CARD) + deep * (wide + 1) + deep + CARD
}

pub const fn genes_of(state: usize, wide: usize, deep: usize) -> usize {
    play_genes(state, wide, deep) + BID_HIDDEN * BID + BID_HIDDEN + BID
}

/// A network with this many inputs about the table and two layers of these sizes.
#[derive(Clone, Debug)]
pub struct Net<const TABLE: usize, const WIDE: usize, const DEEP: usize> {
    pub genes: Vec<f32>,
}

/// Plays whole rounds in the head of the bot, so it has to be fast.
pub type Fast = Net<STATE, 64, 16>;
/// Looks once at each real decision.
pub type Judge = Net<{ STATE + HISTORY }, 256, 32>;

/// Looks once at each real announcement.
pub type Bidder = Net<BIDS, 128, 32>;

/// The three together.
#[derive(Clone, Debug)]
pub struct Team<F, J> {
    pub fast: F,
    pub judge: J,
    pub bidder: Bidder,
}

/// The networks that play in the game.
pub type Champion = Team<Fast, Judge>;

impl Champion {
    /// The networks that play in the game.
    pub fn new() -> Self {
        Self {
            fast: Fast::from_bytes(include_bytes!("champion/fast.net")),
            judge: Judge::from_bytes(include_bytes!("champion/judge.net")),
            bidder: Bidder::from_bytes(include_bytes!("champion/bidder.net")),
        }
    }
}

impl Default for Champion {
    fn default() -> Self {
        Self::new()
    }
}

impl<F: Mind, J: Mind> Mind for Team<F, J> {
    fn values(&self, round: &Round, look: impl FnMut(u8, f32)) {
        self.fast.values(round, look);
    }

    fn expect(&self, hand: u64, trump_card: u8, place: usize, sum: i32) -> f32 {
        self.fast.expect(hand, trump_card, place, sum)
    }

    fn judge(&self, round: &Round, look: impl FnMut(u8, f32)) {
        self.judge.values(round, look);
    }

    fn judge_bids(
        &self,
        round: &Round,
        trump_card: u8,
        place: usize,
        bids: &[u8],
        mut look: impl FnMut(u8, f32),
    ) {
        let mut state = [0.0; BIDS];
        let options = weigh_bids(round, trump_card, place, bids, &mut state);
        self.bidder
            .score(&state, &options, |i, value| look(bids[i], value));
    }
}

pub fn bend(x: f32) -> f32 {
    x.max(0.1 * x)
}

fn mix<const H: usize>(layer: &mut [f32; H], weights: &[f32], input: &[f32]) {
    for (column, x) in weights.as_chunks::<H>().0.iter().zip(input) {
        if *x == 0.0 {
            continue;
        }
        for (sum, weight) in layer.iter_mut().zip(column) {
            *sum += weight * x;
        }
    }
}

fn dot(weights: &[f32], input: &[f32]) -> f32 {
    weights.iter().zip(input).map(|(w, x)| w * x).sum()
}

/// What a seat sees when it takes a closer look at its announcement, for the
/// whole hand and for every announcement in question.
pub fn weigh_bids(
    round: &Round,
    trump_card: u8,
    place: usize,
    bids: &[u8],
    state: &mut [f32],
) -> Vec<[f32; CARD]> {
    let hand = round.hands[round.turn];
    let cards = hand.count_ones() as usize;
    let mut sum = 0;
    state.fill(0.0);
    for before in 0..place {
        let bid = round.bids[(round.first + before) % SEATS];
        sum += i32::from(bid);
        state[48 + 2 * before] = f32::from(bid) / 3.0;
        state[49 + 2 * before] = f32::from(bid) / cards as f32;
    }
    let plain = weigh(hand, trump_card, place, sum);
    state[..BID].copy_from_slice(&plain);
    ranks(hand, &mut state[BID..]);
    state[44 + place] = 1.0;
    state[54 + cards - 3] = 1.0;
    let likely = 4.0 * (plain[3] + plain[5]);
    let option = |bid: &u8| {
        let mut option = [0.0; CARD];
        option[usize::from(*bid)] = 1.0;
        let bid = f32::from(*bid);
        option[13] = bid / cards as f32;
        option[14] = (bid - likely) / 3.0;
        option[15] = (bid - likely).abs() / 3.0;
        option[16] = (sum as f32 + bid - cards as f32) / 4.0;
        option[17] = f32::from(place == 3) * option[16];
        option
    };
    bids.iter().map(option).collect()
}

/// Counts the cards of each rank, trumps apart.
fn ranks(cards: u64, counts: &mut [f32]) {
    for card in bits(cards) {
        let rank = if card >= 39 { card - 39 } else { 13 + card / 3 };
        counts[usize::from(rank)] += 0.5;
    }
}

/// Fills in `HISTORY`.
pub fn remember(round: &Round, state: &mut [f32]) {
    let seat = round.turn;
    let hand = round.hands[seat];
    state.fill(0.0);
    for other in 1..SEATS {
        let s = (seat + other) % SEATS;
        ranks(round.played[s], &mut state[(other - 1) * 26..]);
        let cards = (hand | round.played[seat]).count_ones() as f32;
        state[134 + 2 * (other - 1)] = f32::from(round.bids[s]) / 3.0;
        state[135 + 2 * (other - 1)] = f32::from(round.bids[s]) / cards;
    }
    ranks(hand, &mut state[78..]);
    ranks(ALL & !hand & !round.seen, &mut state[104..]);
    state[130 + (seat + SEATS - round.first) % SEATS] = 1.0;
}

/// What the seat to move sees, for the whole hand and for every distinct card.
pub fn look_at(round: &Round, state: &mut [f32; STATE], mut each: impl FnMut(u8, &[f32; CARD])) {
    let seat = round.turn;
    let hand = round.hands[seat];
    let options = legal(hand);
    let left = hand.count_ones() as f32;
    let unseen = ALL & !hand & !round.seen;
    let hidden = (unseen.count_ones() as f32).max(1.0);
    let trumps_out = (unseen & TRUMPS).count_ones() as f32;
    let need_of = |s: usize| f32::from(round.bids[s] - round.won[s]);
    let need = need_of(seat);
    let followers = SEATS - 1 - round.on_table;
    // The chance that one follower with this many cards holds no trump.
    let mut no_trump = 1.0f32;
    let share = 1.0 - trumps_out / hidden;
    let mut free_of_trump = 1.0;
    for _ in 0..left as usize {
        no_trump *= share;
    }
    let mut wanted = 0.0;
    for other in 1..SEATS {
        let s = (seat + other) % SEATS;
        let need = need_of(s);
        wanted += need.max(0.0);
        if other <= followers && !round.void[s] {
            free_of_trump *= no_trump;
        }
        let at = 18 + (other - 1) * 4;
        state[at] = need.clamp(-3.0, 6.0) / 3.0;
        state[at + 1] = f32::from(need <= 0.0);
        state[at + 2] = f32::from(round.void[s]);
        state[at + 3] = f32::from(round.on_table > 0 && round.best_seat == s);
    }
    state[PLAIN..].fill(0.0);
    let mut chance = [0.0f32; 52];
    let (mut future, mut strong, mut sure) = (0.0, 0.0, 0.0);
    for card in bits(hand) {
        let higher = (unseen >> card).count_ones();
        let rank = if card >= 39 {
            (higher as usize).min(TRUMP_RANKS - 1)
        } else {
            let others = (unseen & !TRUMPS) >> card;
            TRUMP_RANKS + (others.count_ones() as usize).min(RANKS - TRUMP_RANKS - 1)
        };
        state[PLAIN + rank] += 0.5;
        let higher = higher as f32;
        let one = 1.0 - higher / hidden;
        let cube = one * one * one;
        chance[card as usize] = one;
        future += cube;
        strong += cube * cube * one * one;
        sure += f32::from(higher == 0.0);
    }
    state[..18].copy_from_slice(&[
        1.0,
        need.clamp(-3.0, 6.0) / 3.0,
        (need / left).clamp(-1.0, 1.5),
        f32::from(need <= 0.0),
        f32::from(need >= left),
        (wanted + need.max(0.0) - left) / left.max(3.0),
        followers as f32 / 3.0,
        f32::from(followers == 0),
        f32::from(followers == 3),
        left / 12.0,
        trumps_out / 13.0,
        (hand & TRUMPS).count_ones() as f32 / left,
        (future - need).clamp(-4.0, 4.0) / 3.0,
        (strong - need).clamp(-4.0, 4.0) / 3.0,
        sure / left,
        f32::from(round.best.max(0)) / 51.0,
        f32::from(round.best >= 39),
        no_trump,
    ]);
    let above_best = if round.on_table == 0 {
        0
    } else {
        (unseen >> round.best).count_ones()
    } as f32;
    state[30..PLAIN].copy_from_slice(&[
        hidden / 40.0,
        above_best / hidden,
        above_best.min(8.0) / 8.0,
        f32::from(round.on_table > 0 && above_best == 0.0),
    ]);
    let lowest = options.trailing_zeros() as u8;
    let highest = 63 - options.leading_zeros() as u8;
    let over = (options >> (round.best + 1)) << (round.best + 1);
    let cheapest = if over == 0 {
        99
    } else {
        over.trailing_zeros() as u8
    };
    for card in bits(round.distinct()) {
        let one = chance[card as usize];
        let cube = one * one * one;
        let beats = card as i8 > round.best;
        let mut take = f32::from(beats);
        for _ in 0..followers {
            take *= one;
        }
        let safe = if card >= 39 {
            take
        } else {
            take * free_of_trump
        };
        let after = need - safe - (future - cube);
        let higher = (unseen >> card).count_ones() as f32;
        let wants = f32::from(need > 0.0);
        each(
            card,
            &[
                take,
                f32::from(beats),
                one,
                cube,
                after.clamp(-3.0, 3.0) / 3.0,
                after.abs().min(3.0) / 3.0,
                (hand & ((1 << card) - 1)).count_ones() as f32 / left,
                (hand >> card).count_ones() as f32 / left,
                f32::from(card >= 39),
                f32::from(card) / 51.0,
                safe,
                f32::from(higher == 0.0),
                safe * wants,
                safe * (1.0 - wants),
                higher.min(8.0) / 8.0,
                f32::from(card == lowest),
                f32::from(card == highest),
                f32::from(card == cheapest),
            ],
        );
    }
}

/// What a seat sees when it announces.
pub fn weigh(hand: u64, trump_card: u8, place: usize, sum: i32) -> [f32; BID] {
    let cards = hand.count_ones() as f32;
    let unseen = ALL & !hand & !(1 << trump_card);
    let hidden = unseen.count_ones() as f32;
    let (mut p1, mut p3, mut p8, mut t1, mut t3, mut sure) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for card in bits(hand) {
        let higher = (unseen >> card).count_ones() as f32;
        let one = 1.0 - higher / hidden;
        let cube = one * one * one;
        sure += f32::from(higher == 0.0);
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
    let before = (sum as f32 - cards / 4.0 * place as f32) / 4.0;
    [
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
        f32::from(place == 0),
        f32::from(place == 3),
        place as f32 / 3.0,
        before,
        f32::from(place == 3) * before,
        f32::from(trump_card - 39) / 12.0,
        sure / 4.0,
        (hand >> 33 & 63).count_ones() as f32 / 4.0,
    ]
}

impl<const TABLE: usize, const WIDE: usize, const DEEP: usize> Net<TABLE, WIDE, DEEP> {
    pub fn new(genes: Vec<f32>) -> Self {
        assert_eq!(genes.len(), genes_of(TABLE, WIDE, DEEP));
        Self { genes }
    }

    /// Reads the output of `to_bytes` or `pack`.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let (step, small) = bytes.split_first_chunk::<4>().expect("network");
        if small.len() == 2 * genes_of(TABLE, WIDE, DEEP) {
            let step = f32::from_le_bytes(*step);
            let genes = small.as_chunks::<2>().0.iter();
            return Self::new(
                genes
                    .map(|b| step * f32::from(i16::from_le_bytes(*b)))
                    .collect(),
            );
        }
        let genes = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b));
        Self::new(genes.collect())
    }

    /// The value of every option at this table.
    fn score(
        &self,
        state: &[f32; TABLE],
        options: &[[f32; CARD]],
        mut look: impl FnMut(usize, f32),
    ) {
        let mut base = [0.0; WIDE];
        mix(&mut base, &self.genes[..WIDE * TABLE], state);
        let weights = &self.genes[WIDE * TABLE..WIDE * (TABLE + CARD)];
        let (second, out) = self.genes[WIDE * (TABLE + CARD)..play_genes(TABLE, WIDE, DEEP)]
            .split_at(DEEP * (WIDE + 1));
        let (second, offsets) = second.split_at(DEEP * WIDE);
        for (i, input) in options.iter().enumerate() {
            let mut layer = base;
            mix(&mut layer, weights, input);
            layer.iter_mut().for_each(|x| *x = bend(*x));
            let mut top = [0.0; DEEP];
            top.copy_from_slice(offsets);
            mix(&mut top, second, &layer);
            let deep: f32 = top.iter().zip(out).map(|(sum, w)| bend(*sum) * w).sum();
            look(i, deep + dot(&out[DEEP..], input));
        }
    }

    /// Half as large as `to_bytes`: rounds every weight to one of 65,535 steps.
    pub fn pack(&self) -> Vec<u8> {
        let top = self
            .genes
            .iter()
            .fold(0.0f32, |top, gene| top.max(gene.abs()));
        let step = top.max(f32::MIN_POSITIVE) / f32::from(i16::MAX);
        let mut bytes = step.to_le_bytes().to_vec();
        for gene in &self.genes {
            bytes.extend(((gene / step).round() as i16).to_le_bytes());
        }
        bytes
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.genes.iter().flat_map(|g| g.to_le_bytes()).collect()
    }
}

impl<const TABLE: usize, const WIDE: usize, const DEEP: usize> Mind for Net<TABLE, WIDE, DEEP> {
    fn values(&self, round: &Round, mut look: impl FnMut(u8, f32)) {
        let mut state = [0.0; TABLE];
        let (plain, history) = state.split_first_chunk_mut::<STATE>().expect("inputs");
        if !history.is_empty() {
            remember(round, history);
        }
        let mut cards = [[0.0; CARD]; 13];
        let mut names = [0; 13];
        let mut count = 0;
        look_at(round, plain, |card, input| {
            (names[count], cards[count]) = (card, *input);
            count += 1;
        });
        self.score(&state, &cards[..count], |i, value| look(names[i], value));
    }

    fn expect(&self, hand: u64, trump_card: u8, place: usize, sum: i32) -> f32 {
        let input = weigh(hand, trump_card, place, sum);
        let genes = &self.genes[play_genes(TABLE, WIDE, DEEP)..];
        let mut layer = [0.0; BID_HIDDEN];
        mix(&mut layer, &genes[..BID_HIDDEN * BID], &input);
        let out = &genes[BID_HIDDEN * BID..];
        let deep: f32 = layer.iter().zip(out).map(|(sum, w)| bend(*sum) * w).sum();
        (deep + dot(&out[BID_HIDDEN..], &input)).clamp(0.0, hand.count_ones() as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brain::deal;

    #[test]
    fn a_network_only_values_allowed_cards() {
        let net = Champion::new();
        let mut rng = fastrand::Rng::with_seed(3);
        for cards in 3..=12 {
            let (round, trump_card) = deal(cards, 0, &mut rng);
            let mut valued = 0;
            net.values(&round, |card, value| {
                assert!(value.is_finite());
                valued |= 1 << card;
            });
            assert_eq!(valued, round.distinct());
            let expected = net.expect(round.hands[0], trump_card, 0, 0);
            assert!((0.0..=cards as f32).contains(&expected));
        }
    }
}
