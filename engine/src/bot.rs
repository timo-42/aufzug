//! Bot decisions. A bot knows what a person in its seat knows: its own hand,
//! the turned-up card, the announcements and the cards played so far. It
//! imagines hands for the others that fit their announcements and the cards
//! they played, and lets its network play every choice to the end.
use crate::brain::{ALL, Mind, Round, TRUMPS, bits, card_at, draw, index, legal, nearest};
use crate::game::{Game, Move, ROUNDS, SEATS};

/// How well a bot plays. Everything but `BEST` takes something away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skill {
    /// The most thousand cards it plays in its head for one decision. Zero plays
    /// by instinct alone.
    pub effort: usize,
    /// How far an announcement is usually off, in tricks, when it is used to
    /// guess a hand.
    pub doubt: f32,
    /// What a point of the others costs, compared with an own point.
    pub envy: f32,
    /// How much the cards that others chose to play say about their hands.
    pub trust: f32,
    /// Imagined hands for every one that is played out: this many are compared
    /// with the cards the others played,
    pub pool: usize,
    /// and for each of those this many are compared with the announcements.
    pub crowd: usize,
    /// How sure it must be that a choice is worse, in standard errors, before
    /// it stops thinking about it.
    pub sure: f32,
    /// Zero plays for points. Otherwise the bot plays for winning the match, and
    /// this is how far, in points, one round usually moves the players apart.
    pub ambition: f32,
    /// How much the first instinct counts next to the search.
    pub instinct: f32,
    /// How unpredictably the others play in its head, in points.
    pub wobble: f32,
    /// Unpredictability of its own moves when it plays by instinct, in points.
    pub slip: f32,
    /// Random error in the value of each choice, in points.
    pub noise: f32,
    /// Chance to overlook each card that was played by the others.
    pub forget: f32,
    /// Whether the announcements of the others say something about their hands.
    pub reads_bids: bool,
    /// Usual error of the announcement, in tricks.
    pub misjudge: f32,
    /// Chance to play any allowed card.
    pub blunder: f32,
}

/// Imagined deals between two looks at what is worth thinking about.
const BATCH: usize = 16;

pub const BEST: Skill = Skill {
    effort: 12,
    doubt: 0.45,
    envy: 1.0,
    trust: 0.7,
    pool: 2,
    crowd: 4,
    sure: 2.5,
    ambition: 0.0,
    instinct: 2.5,
    wobble: 0.5,
    slip: 0.0,
    noise: 0.0,
    forget: 0.0,
    reads_bids: true,
    misjudge: 0.0,
    blunder: 0.0,
};

/// Everything about the round that the seat can see.
#[derive(Clone, Debug)]
struct View {
    seat: usize,
    hand: u64,
    trump_card: u8,
    dealer: usize,
    forbidden: Option<i32>,
    /// The table as the seat sees it: the other hands are empty.
    round: Round,
    /// The cards played this round, in playing order.
    course: Vec<(usize, u8)>,
    scores: [i32; SEATS],
    rounds_left: usize,
    sizes: [usize; SEATS],
    out_of_trump: [bool; SEATS],
    announced: [bool; SEATS],
}

fn normal(rng: &mut fastrand::Rng) -> f32 {
    (-2.0 * (1.0 - rng.f32()).ln()).sqrt() * (std::f32::consts::TAU * rng.f32()).cos()
}

impl View {
    fn new(game: &Game, seat: usize) -> Self {
        let trump = game.trump();
        let mut played = [0; SEATS];
        for card in &game.played {
            played[card.seat] |= 1 << index(card.card, trump);
        }
        let trump_card = index(game.trump_card, trump);
        let hand = game.hands[seat]
            .iter()
            .fold(0, |set, card| set | 1 << index(*card, trump));
        let mut hands = [0; SEATS];
        hands[seat] = hand;
        let on_table: Vec<_> = game
            .trick
            .iter()
            .map(|p| (index(p.card, trump), p.seat))
            .collect();
        let best = on_table.iter().max();
        Self {
            seat,
            hand,
            trump_card,
            dealer: game.dealer,
            forbidden: game.forbidden_bid().map(|bid| bid as i32),
            round: Round {
                hands,
                seen: played.iter().fold(1 << trump_card, |all, set| all | set),
                played,
                first: (game.dealer + 1) % SEATS,
                bids: game.bids.map(|bid| bid.unwrap_or(0) as i8),
                won: game.won.map(|won| won as i8),
                turn: seat,
                on_table: on_table.len(),
                best: best.map_or(-1, |(card, _)| *card as i8),
                best_seat: best.map_or(0, |(_, seat)| *seat),
                void: game.out_of_trump,
            },
            course: game
                .played
                .iter()
                .map(|p| (p.seat, index(p.card, trump)))
                .collect(),
            scores: game.scores(),
            rounds_left: ROUNDS - 1 - game.round,
            sizes: std::array::from_fn(|s| game.hands[s].len()),
            out_of_trump: game.out_of_trump,
            announced: game.bids.map(|bid| bid.is_some()),
        }
    }

    /// Overlooks some of the cards that others played in earlier tricks.
    fn forget(&mut self, chance: f32, rng: &mut fastrand::Rng) {
        for seat in (0..SEATS).filter(|s| *s != self.seat) {
            for card in bits(self.round.played[seat]) {
                if card as i8 != self.round.best && rng.f32() < chance {
                    self.round.seen &= !(1 << card);
                    self.round.played[seat] &= !(1 << card);
                }
            }
            self.out_of_trump[seat] &= rng.f32() >= chance;
            self.round.void[seat] = self.out_of_trump[seat];
        }
    }

    /// Announcements before this place in the round.
    fn sum_before(&self, place: usize) -> i32 {
        (1..=place)
            .map(|p| i32::from(self.round.bids[(self.dealer + p) % SEATS]))
            .sum()
    }

    /// Hands that fit everything the seat has seen.
    fn imagine(&self, rng: &mut fastrand::Rng) -> [u64; SEATS] {
        let mut hands = [0; SEATS];
        hands[self.seat] = self.hand;
        let mut free = ALL & !self.hand & !self.round.seen;
        // Seats without trumps choose first, so the rest always works out.
        for out in [true, false] {
            for seat in (0..SEATS).filter(|s| *s != self.seat && self.out_of_trump[*s] == out) {
                let allowed = if out { !TRUMPS } else { ALL };
                hands[seat] = draw(&mut free, allowed, self.sizes[seat], rng);
            }
        }
        hands
    }

    /// The logarithm of how well these hands explain the announcements.
    fn fit_bids(&self, hands: &[u64; SEATS], skill: Skill, minds: [&impl Mind; SEATS]) -> f32 {
        let mut fit = 0.0;
        for place in 0..SEATS {
            let seat = (self.dealer + 1 + place) % SEATS;
            if seat != self.seat && self.announced[seat] {
                let hand = hands[seat] | self.round.played[seat];
                let wish = minds[seat].expect(hand, self.trump_card, place, self.sum_before(place));
                let gap = f32::from(self.round.bids[seat]) - wish;
                fit -= gap * gap / (2.0 * skill.doubt * skill.doubt);
            }
        }
        fit
    }

    /// The logarithm of how well these hands explain the cards that were played.
    fn fit_cards(&self, hands: &[u64; SEATS], skill: Skill, minds: [&impl Mind; SEATS]) -> f32 {
        let mut fit = 0.0;
        let mut round = Round {
            hands: std::array::from_fn(|s| hands[s] | self.round.played[s]),
            seen: 1 << self.trump_card,
            played: [0; SEATS],
            first: self.round.first,
            bids: self.round.bids,
            won: [0; SEATS],
            turn: (self.dealer + 1) % SEATS,
            on_table: 0,
            best: -1,
            best_seat: 0,
            void: [false; SEATS],
        };
        for &(seat, card) in &self.course {
            let options = legal(round.hands[seat]);
            if options & (1 << card) == 0 {
                return -1000.0;
            }
            if seat != self.seat {
                let options = round.distinct();
                if options & (options - 1) != 0 {
                    let same = 63 - (options & ((2 << card) - 1)).leading_zeros() as u8;
                    let (mut chosen, mut top) = (0.0, f32::MIN);
                    let mut values = [0.0; 13];
                    let mut count = 0;
                    minds[seat].values(&round, |option, value| {
                        if option == same {
                            chosen = value;
                        }
                        top = top.max(value);
                        values[count] = value;
                        count += 1;
                    });
                    let sum: f32 = values[..count].iter().map(|v| (v - top).exp()).sum();
                    // People and other bots do not always think like this network.
                    let chance = 0.85 * (chosen - top).exp() / sum + 0.15 / count as f32;
                    fit += skill.trust * chance.ln();
                }
            }
            round.play(card);
        }
        fit
    }

    /// Imagined deals, in which likely ones come more often.
    fn deals(
        &self,
        count: usize,
        skill: Skill,
        minds: [&impl Mind; SEATS],
        rng: &mut fastrand::Rng,
    ) -> Vec<[u64; SEATS]> {
        let reads_bids =
            skill.reads_bids && (0..SEATS).any(|s| s != self.seat && self.announced[s]);
        let reads_cards = self.reads_cards(skill);
        let some = count * if reads_cards { skill.pool } else { 1 };
        let many = some * if reads_bids { skill.crowd } else { 1 };
        let mut deals: Vec<_> = (0..many).map(|_| self.imagine(rng)).collect();
        if reads_bids {
            deals = choose_by(&deals, some, rng, |hands| {
                self.fit_bids(hands, skill, minds)
            });
        }
        if reads_cards {
            deals = choose_by(&deals, count, rng, |hands| {
                self.fit_cards(hands, skill, minds)
            });
        }
        deals
    }

    fn reads_cards(&self, skill: Skill) -> bool {
        skill.trust > 0.0 && self.course.iter().any(|(seat, _)| *seat != self.seat)
    }

    /// What the end of this round is worth, in points.
    fn worth(&self, round: &Round, skill: Skill) -> f32 {
        let points = round.points();
        if skill.ambition <= 0.0 {
            let others: i32 = points.iter().sum::<i32>() - points[self.seat];
            return points[self.seat] as f32 - skill.envy * others as f32 / 3.0;
        }
        // The chance to win from the new score, scaled back to points.
        let scale = skill.ambition * (self.rounds_left as f32 + 0.05).sqrt();
        let own = self.scores[self.seat] + points[self.seat];
        let rivals: f32 = (0..SEATS)
            .map(|s| ((self.scores[s] + points[s] - own) as f32 / scale).exp())
            .sum();
        16.0 / 3.0 * scale / rivals
    }

    /// What this choice is worth in this deal.
    fn play_out(
        &self,
        choice: u8,
        hands: &[u64; SEATS],
        skill: Skill,
        minds: [&impl Mind; SEATS],
        luck: u64,
    ) -> f32 {
        let mut round = self.round;
        round.hands = *hands;
        if self.announced[self.seat] {
            round.play(choice);
        } else {
            let place = (self.seat + SEATS - self.dealer - 1) % SEATS;
            round.bids[self.seat] = choice as i8;
            for later in place + 1..SEATS {
                let seat = (self.dealer + 1 + later) % SEATS;
                let sum = (1..=later)
                    .map(|p| i32::from(round.bids[(self.dealer + p) % SEATS]))
                    .sum();
                round.bids[seat] = minds[seat].bid(hands[seat], self.trump_card, later, sum);
            }
            round.turn = (self.dealer + 1) % SEATS;
        }
        if skill.wobble <= 0.0 {
            round.finish(minds);
            return self.worth(&round, skill);
        }
        let mut rng = fastrand::Rng::with_seed(luck);
        while round.hands[round.turn] != 0 {
            let card = if round.turn == self.seat {
                minds[self.seat].card(&round)
            } else {
                wobbly(&round, skill.wobble, minds[round.turn], &mut rng)
            };
            round.play(card);
        }
        self.worth(&round, skill)
    }

    /// The average worth of every choice, and what instinct adds. All choices see the same deals, and
    /// clearly worse ones drop out early.
    fn compare(
        &self,
        choices: &[u8],
        skill: Skill,
        minds: [&impl Mind; SEATS],
        rng: &mut fastrand::Rng,
    ) -> (Vec<f32>, Vec<f32>) {
        let cards: usize = self.sizes.iter().sum();
        let reading = if self.reads_cards(skill) {
            skill.pool * self.course.len()
        } else {
            0
        };
        let mut time = skill.effort * 1000;
        let mut worths: Vec<Vec<f32>> = vec![Vec::new(); choices.len()];
        let mut bonus = vec![0.0; choices.len()];
        if skill.instinct > 0.0 && self.announced[self.seat] {
            minds[self.seat].judge(&self.round, |card, value| {
                if let Some(i) = choices.iter().position(|c| *c == card) {
                    bonus[i] = skill.instinct * value;
                }
            });
        } else if skill.instinct > 0.0 {
            let place = (self.seat + SEATS - self.dealer - 1) % SEATS;
            let mut i = 0;
            let mind = minds[self.seat];
            mind.judge_bids(&self.round, self.trump_card, place, choices, |_, value| {
                bonus[i] = skill.instinct * value;
                i += 1;
            });
        }
        let mut open: Vec<usize> = (0..choices.len()).collect();
        while open.len() > 1 {
            let cost = open.len() * cards + reading;
            let count = (time / cost.max(1)).min(BATCH);
            if count == 0 || (count < BATCH && !worths[open[0]].is_empty()) {
                break;
            }
            time -= count * cost;
            for hands in &self.deals(count, skill, minds, rng) {
                let luck = rng.u64(..);
                for i in &open {
                    worths[*i].push(self.play_out(choices[*i], hands, skill, minds, luck));
                }
            }
            let best = open
                .iter()
                .copied()
                .max_by(|a, b| {
                    let [a, b] = [a, b].map(|i| bonus[*i] + mean(&worths[*i]));
                    a.total_cmp(&b)
                })
                .unwrap_or(0);
            let lead = worths[best].clone();
            open.retain(|i| {
                let head = bonus[best] - bonus[*i];
                *i == best || !clearly_better(&lead, &worths[*i], head, skill.sure)
            });
        }
        (worths.iter().map(|w| mean(w)).collect(), bonus)
    }
}

/// The usual random error that turns values into chances (Gumbel's law).
fn surprise(rng: &mut fastrand::Rng) -> f32 {
    -(-(1.0 - rng.f32()).ln()).max(1e-9).ln()
}

/// A card from someone who does not always play what this network would.
pub fn wobbly(round: &Round, wobble: f32, mind: &impl Mind, rng: &mut fastrand::Rng) -> u8 {
    let options = round.distinct();
    if options & (options - 1) == 0 {
        return options.trailing_zeros() as u8;
    }
    let (mut best, mut best_value) = (0, f32::MIN);
    mind.values(round, |card, value| {
        let value = value + wobble * surprise(rng);
        if value > best_value {
            (best, best_value) = (card, value);
        }
    });
    best
}

fn mean(values: &[f32]) -> f32 {
    values.iter().sum::<f32>() / values.len().max(1) as f32
}

/// Whether the lead over the same deals is more than luck.
fn clearly_better(lead: &[f32], other: &[f32], head: f32, sure: f32) -> bool {
    let n = lead.len() as f32;
    let gap = mean(lead) - mean(other);
    let spread: f32 = lead
        .iter()
        .zip(other)
        .map(|(a, b)| (a - b - gap).powi(2))
        .sum();
    // One more unlucky deal is always possible.
    gap + head > sure * ((spread + 25.0) / (n * n)).sqrt()
}

/// Draws `count` deals by how well they fit. Likely ones can come several times.
fn choose_by(
    deals: &[[u64; SEATS]],
    count: usize,
    rng: &mut fastrand::Rng,
    fit: impl Fn(&[u64; SEATS]) -> f32,
) -> Vec<[u64; SEATS]> {
    let fits: Vec<f32> = deals.iter().map(fit).collect();
    let top = fits.iter().copied().fold(f32::MIN, f32::max);
    let weights: Vec<f32> = fits.iter().map(|fit| (fit - top).exp()).collect();
    let step = weights.iter().sum::<f32>() / count as f32;
    let mut mark = rng.f32() * step;
    let mut chosen = Vec::with_capacity(count);
    for (hands, weight) in deals.iter().zip(&weights) {
        while mark < *weight && chosen.len() < count {
            chosen.push(*hands);
            mark += step;
        }
        mark -= weight;
    }
    chosen
}

/// The best choice after adding the errors of this skill.
fn pick(values: &[f32], skill: Skill, rng: &mut fastrand::Rng) -> usize {
    let judged = values.iter().map(|value| {
        if skill.noise > 0.0 {
            value + normal(rng) * skill.noise
        } else {
            *value
        }
    });
    judged
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0, |(i, _)| i)
}

/// A decision and what the bot thought about it, for teaching.
#[derive(Clone, Debug)]
pub struct Thought {
    pub action: Move,
    pub choices: Vec<u8>,
    /// What the search found, without the first instinct.
    pub values: Vec<f32>,
    /// The table as the seat saw it.
    pub round: Round,
    pub trump_card: u8,
    pub place: usize,
    pub sum: i32,
}

/// Decides for the seat whose turn it is. `minds` are how it believes that each
/// seat thinks, its own included.
pub fn think(
    game: &Game,
    skill: Skill,
    minds: [&impl Mind; SEATS],
    rng: &mut fastrand::Rng,
) -> Thought {
    let seat = game.turn;
    let mind = minds[seat];
    let mut view = View::new(game, seat);
    if skill.forget > 0.0 {
        view.forget(skill.forget, rng);
    }
    let place = (seat + SEATS - view.dealer - 1) % SEATS;
    let sum = view.sum_before(place);
    let bidding = !view.announced[seat];
    let cards = view.sizes[seat] as i32;
    let choices: Vec<u8> = if bidding {
        let instinct = mind.expect(view.hand, view.trump_card, place, sum);
        // Far-away announcements only cost time.
        (0..=cards)
            .filter(|b| (*b as f32 - instinct).abs() < 2.5 || (instinct < 1.0 && *b < 3))
            .map(|b| b as u8)
            .collect()
    } else {
        bits(view.round.distinct()).collect()
    };
    let mut values = Vec::new();
    let mut chosen = if skill.effort == 0 {
        if bidding {
            let mut best = (0, f32::MIN);
            mind.judge_bids(
                &view.round,
                view.trump_card,
                place,
                &choices,
                |bid, value| {
                    let value = value + skill.slip * surprise(rng);
                    if value > best.1 && view.forbidden != Some(i32::from(bid)) {
                        best = (bid, value);
                    }
                },
            );
            best.0
        } else if skill.slip > 0.0 {
            wobbly(&view.round, skill.slip, mind, rng)
        } else {
            let mut best = (0, f32::MIN);
            mind.judge(&view.round, |card, value| {
                if value > best.1 {
                    best = (card, value);
                }
            });
            best.0
        }
    } else if choices.len() == 1 {
        choices[0]
    } else {
        let bonus;
        (values, bonus) = view.compare(&choices, skill, minds, rng);
        let mut allowed: Vec<f32> = values.iter().zip(&bonus).map(|(v, b)| v + b).collect();
        if bidding
            && let Some(i) = choices
                .iter()
                .position(|b| view.forbidden == Some(i32::from(*b)))
        {
            allowed[i] = f32::MIN;
        }
        choices[pick(&allowed, skill, rng)]
    };
    let action = if bidding {
        if skill.misjudge > 0.0 {
            let wish = f32::from(chosen) + normal(rng) * skill.misjudge;
            chosen = nearest(wish, cards, view.forbidden) as u8;
        }
        Move::Bid(usize::from(chosen))
    } else {
        if skill.blunder > 0.0 && rng.f32() < skill.blunder {
            chosen = choices[rng.usize(..choices.len())];
        }
        Move::Play(card_at(chosen, game.trump()))
    };
    Thought {
        action,
        choices,
        values,
        round: view.round,
        trump_card: view.trump_card,
        place,
        sum,
    }
}

pub fn choose(game: &Game, skill: Skill, mind: &impl Mind, rng: &mut fastrand::Rng) -> Move {
    think(game, skill, [mind; SEATS], rng).action
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Phase;
    use crate::net::Champion;

    fn champion() -> Champion {
        Champion::new()
    }

    /// Calls `look` before every move of a match between four bots.
    fn play(skill: Skill, seed: u64, mut look: impl FnMut(&Game)) -> Game {
        let brain = champion();
        let mut rng = fastrand::Rng::with_seed(seed);
        let mut game = Game::new(fastrand::Rng::with_seed(seed));
        while game.phase != Phase::GameOver {
            if matches!(game.phase, Phase::Bidding | Phase::Playing) {
                look(&game);
                let action = choose(&game, skill, &brain, &mut rng);
                game.act(action).expect("allowed move");
            } else {
                game.advance();
            }
        }
        game
    }

    #[test]
    fn bots_of_every_kind_finish_a_match_by_the_rules() {
        let clumsy = Skill {
            effort: 5,
            doubt: 1.0,
            envy: 0.0,
            trust: 0.0,
            pool: 1,
            crowd: 1,
            sure: 2.0,
            ambition: 0.0,
            instinct: 0.0,
            wobble: 0.0,
            slip: 0.0,
            noise: 3.0,
            forget: 0.5,
            reads_bids: false,
            misjudge: 1.0,
            blunder: 0.3,
        };
        let instinct = Skill { effort: 0, ..BEST };
        for skill in [BEST, clumsy, instinct] {
            let game = play(skill, 7, |_| {});
            assert_eq!(game.history.len(), ROUNDS);
            for round in &game.history {
                assert_eq!(
                    round.seats.iter().map(|s| s.won).sum::<usize>(),
                    round.cards
                );
                assert_ne!(
                    round.seats.iter().map(|s| s.bid).sum::<usize>(),
                    round.cards
                );
            }
        }
    }

    #[test]
    fn imagined_hands_fit_what_the_seat_has_seen() {
        let brain = champion();
        let mut rng = fastrand::Rng::with_seed(11);
        play(Skill { effort: 0, ..BEST }, 11, |game| {
            let view = View::new(game, game.turn);
            let mut deals = view.deals(3, BEST, [&brain; SEATS], &mut rng);
            assert_eq!(deals.len(), 3);
            deals.push(view.imagine(&mut rng));
            for hands in &deals {
                let mut all = view.round.seen;
                for (seat, hand) in hands.iter().enumerate() {
                    assert_eq!(hand.count_ones() as usize, game.hands[seat].len());
                    assert_eq!(hand & all, 0, "a card twice");
                    assert!(!game.out_of_trump[seat] || hand & TRUMPS == 0);
                    all |= hand;
                }
            }
        });
    }

    #[test]
    fn a_bot_decides_without_the_hidden_cards() {
        let brain = champion();
        play(Skill { effort: 0, ..BEST }, 13, |game| {
            let seat = game.turn;
            let mut other = game.clone();
            // The neighbours exchange their hands. This seat must not notice.
            let (a, b) = ((seat + 1) % SEATS, (seat + 2) % SEATS);
            if other.hands[a].len() != other.hands[b].len() {
                return;
            }
            other.hands.swap(a, b);
            let skill = Skill { effort: 3, ..BEST };
            let decide = |game| choose(game, skill, &brain, &mut fastrand::Rng::with_seed(1));
            assert_eq!(decide(game), decide(&other));
        });
    }
}
