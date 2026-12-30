//! Expert iteration. The search plays against itself and writes down what it
//! thought about every choice. The network learns to see that at a glance, and
//! the next, better search thinks with the new network.
use crate::evolve::{THREADS, normal, parallel};
use aufzug::bot::{BEST, Skill, think};
use aufzug::brain::Round;
use aufzug::game::{Game, Move, Phase, SEATS};
use aufzug::net::{
    BID, BID_HIDDEN, CARD, DEEP, GENES, HIDDEN, Net, PLAY_GENES, STATE, bend, look_at, weigh,
};
use std::{fs, time::Instant};

/// Differences of about this many points make a choice clearly better.
const SHARPNESS: f32 = 1.0;

/// One decision of the search: what it saw and what every choice was worth.
struct Note {
    /// The table; when announcing only the own hand matters.
    round: Round,
    trump_card: u8,
    /// Place and sum of the announcements before, only when announcing.
    bidding: Option<(u8, i8)>,
    choices: Vec<u8>,
    values: Vec<f32>,
}

impl Note {
    fn write(&self, out: &mut Vec<u8>) {
        let r = &self.round;
        out.extend(r.hands[r.turn].to_le_bytes());
        out.extend(r.seen.to_le_bytes());
        out.extend(r.bids.map(|x| x as u8));
        out.extend(r.won.map(|x| x as u8));
        out.extend(r.void.map(u8::from));
        out.extend([
            r.turn as u8,
            r.on_table as u8,
            r.best as u8,
            r.best_seat as u8,
        ]);
        let (place, sum) = self.bidding.unwrap_or((9, 0));
        out.extend([self.trump_card, place, sum as u8, self.choices.len() as u8]);
        for (choice, value) in self.choices.iter().zip(&self.values) {
            out.push(*choice);
            out.extend(value.to_le_bytes());
        }
    }

    fn read(from: &mut &[u8]) -> Option<Self> {
        fn take<const N: usize>(from: &mut &[u8]) -> Option<[u8; N]> {
            let (first, rest) = from.split_first_chunk::<N>()?;
            *from = rest;
            Some(*first)
        }
        let hand = u64::from_le_bytes(take(from)?);
        let seen = u64::from_le_bytes(take(from)?);
        let bids = take::<SEATS>(from)?.map(|x| x as i8);
        let won = take::<SEATS>(from)?.map(|x| x as i8);
        let void = take::<SEATS>(from)?.map(|x| x != 0);
        let [turn, on_table, best, best_seat] = take(from)?;
        let [trump_card, place, sum, count] = take(from)?;
        let mut hands = [0; SEATS];
        hands[usize::from(turn)] = hand;
        let (mut choices, mut values) = (Vec::new(), Vec::new());
        for _ in 0..count {
            choices.push(take::<1>(from)?[0]);
            values.push(f32::from_le_bytes(take(from)?));
        }
        Some(Self {
            round: Round {
                hands,
                seen,
                bids,
                won,
                turn: usize::from(turn),
                on_table: usize::from(on_table),
                best: best as i8,
                best_seat: usize::from(best_seat),
                void,
            },
            trump_card,
            bidding: (place < 9).then_some((place, sum as i8)),
            choices,
            values,
        })
    }

    fn top(&self) -> f32 {
        self.values.iter().copied().fold(f32::MIN, f32::max)
    }

    fn lesson(&self) -> Lesson {
        if let Some((place, sum)) = self.bidding {
            let top = self.top();
            let best = self.values.iter().position(|v| *v == top).unwrap_or(0);
            let hand = self.round.hands[self.round.turn];
            return Lesson::Bid {
                input: weigh(hand, self.trump_card, usize::from(place), i32::from(sum)),
                target: f32::from(self.choices[best]),
            };
        }
        let mut state = [0.0; STATE];
        let mut cards = Vec::new();
        look_at(&self.round, &mut state, |_, input| cards.push(*input));
        assert_eq!(cards.len(), self.values.len());
        Lesson::Play {
            state,
            cards,
            worth: self.values.clone(),
        }
    }
}

enum Lesson {
    Play {
        state: [f32; STATE],
        cards: Vec<[f32; CARD]>,
        worth: Vec<f32>,
    },
    Bid {
        input: [f32; BID],
        target: f32,
    },
}

fn load(files: &[String]) -> Vec<Note> {
    let mut notes = Vec::new();
    for file in files {
        let bytes = fs::read(file).expect("lessons");
        let mut rest = bytes.as_slice();
        while let Some(note) = Note::read(&mut rest) {
            notes.push(note);
        }
    }
    notes
}

/// `lab collect <net> <file> <matches> <effort> <seed>`: writes down thoughts.
pub fn collect(args: &[String]) {
    let net = Net::from_bytes(&fs::read(&args[0]).expect("net"));
    let number = |i: usize| args[i].parse::<usize>().expect("number");
    let (matches, effort, seed) = (number(2), number(3), number(4) as u64);
    let skill = Skill {
        effort,
        sure: 3.0,
        ..BEST
    };
    let start = Instant::now();
    let all = parallel(matches, |i| {
        let mut rng = fastrand::Rng::with_seed(seed * 1_000_003 + i as u64 * 104_729);
        let mut game = Game::new(rng.fork());
        let mut out = Vec::new();
        let mut count = 0;
        while game.phase != Phase::GameOver {
            if !matches!(game.phase, Phase::Bidding | Phase::Playing) {
                game.advance();
                continue;
            }
            let thought = think(&game, skill, &net, &mut rng);
            let mut action = thought.action;
            if !thought.values.is_empty() {
                let bidding = matches!(action, Move::Bid(_));
                let note = Note {
                    round: thought.round,
                    trump_card: thought.trump_card,
                    bidding: bidding.then_some((thought.place as u8, thought.sum as i8)),
                    choices: thought.choices,
                    values: thought.values,
                };
                note.write(&mut out);
                count += 1;
                // Some odd moves, so that the network sees such rounds too.
                if let Move::Bid(bid) = action {
                    if rng.f32() < 0.15 {
                        let odd = if rng.bool() {
                            bid + 1
                        } else {
                            bid.saturating_sub(1)
                        };
                        if odd <= game.cards() && game.forbidden_bid() != Some(odd) {
                            action = Move::Bid(odd);
                        }
                    }
                } else if rng.f32() < 0.05 {
                    let legal = game.legal(game.turn);
                    action = Move::Play(legal[rng.usize(..legal.len())]);
                }
            }
            game.act(action).expect("allowed move");
        }
        (out, count)
    });
    let count: usize = all.iter().map(|a| a.1).sum();
    let bytes: Vec<u8> = all.into_iter().flat_map(|a| a.0).collect();
    fs::write(&args[1], bytes).expect("save");
    println!("{count} lessons in {}s", start.elapsed().as_secs());
}

fn add(to: &mut [f32], factor: f32, input: &[f32]) {
    to.iter_mut().zip(input).for_each(|(t, x)| *t += factor * x);
}

fn slope(x: f32) -> f32 {
    if x > 0.0 { 1.0 } else { 0.1 }
}

/// Adds the gradient of one lesson and returns its error.
fn study(genes: &[f32], lesson: &Lesson, gradient: &mut [f32]) -> f32 {
    match lesson {
        Lesson::Play {
            state,
            cards,
            worth,
        } => {
            let split = HIDDEN * STATE;
            let end = HIDDEN * (STATE + CARD);
            let mut base = [0.0; HIDDEN];
            for (i, x) in state.iter().enumerate() {
                add(&mut base, *x, &genes[i * HIDDEN..(i + 1) * HIDDEN]);
            }
            let out = end + DEEP * (HIDDEN + 1);
            let mut layers = Vec::with_capacity(cards.len());
            let mut values = Vec::with_capacity(cards.len());
            for input in cards {
                let mut layer = base;
                for (i, x) in input.iter().enumerate() {
                    let at = split + i * HIDDEN;
                    add(&mut layer, *x, &genes[at..at + HIDDEN]);
                }
                let mut deep = [0.0; DEEP];
                deep.copy_from_slice(&genes[end + DEEP * HIDDEN..out]);
                for (h, x) in layer.iter().enumerate() {
                    let at = end + h * DEEP;
                    add(&mut deep, bend(*x), &genes[at..at + DEEP]);
                }
                let ends = &genes[out..PLAY_GENES];
                let high: f32 = deep.iter().zip(ends).map(|(s, w)| bend(*s) * w).sum();
                let flat: f32 = input.iter().zip(&ends[DEEP..]).map(|(x, w)| x * w).sum();
                values.push(high + flat);
                layers.push((layer, deep));
            }
            let top = values.iter().copied().fold(f32::MIN, f32::max);
            let sum: f32 = values.iter().map(|v| (v - top).exp()).sum();
            // How far each choice is from where it should be: worth more than
            // its share of the attention, or less.
            let chances: Vec<f32> = values.iter().map(|v| (v - top).exp() / sum).collect();
            let aims: Vec<f32> = worth
                .iter()
                .zip(&chances)
                .map(|(w, c)| w / SHARPNESS - c.max(1e-9).ln())
                .collect();
            let middle: f32 = aims.iter().zip(&chances).map(|(a, c)| a * c).sum();
            let best = worth.iter().copied().fold(f32::MIN, f32::max);
            let first = values.iter().position(|v| *v == top).unwrap_or(0);
            let error = best - worth[first];
            let mut base_back = [0.0; HIDDEN];
            for ((input, (layer, deep)), (chance, aim)) in
                cards.iter().zip(&layers).zip(chances.iter().zip(&aims))
            {
                let push = chance * (middle - aim);
                let mut deep_back = [0.0; DEEP];
                for d in 0..DEEP {
                    gradient[out + d] += push * bend(deep[d]);
                    deep_back[d] = push * genes[out + d] * slope(deep[d]);
                }
                add(&mut gradient[end + DEEP * HIDDEN..out], 1.0, &deep_back);
                let mut back = [0.0; HIDDEN];
                for h in 0..HIDDEN {
                    let at = end + h * DEEP;
                    add(&mut gradient[at..at + DEEP], bend(layer[h]), &deep_back);
                    let sum: f32 = genes[at..at + DEEP]
                        .iter()
                        .zip(&deep_back)
                        .map(|(w, b)| w * b)
                        .sum();
                    back[h] = sum * slope(layer[h]);
                    base_back[h] += back[h];
                }
                add(&mut gradient[out + DEEP..PLAY_GENES], push, input);
                for (i, x) in input.iter().enumerate() {
                    let at = split + i * HIDDEN;
                    add(&mut gradient[at..at + HIDDEN], *x, &back);
                }
            }
            for (i, x) in state.iter().enumerate() {
                add(&mut gradient[i * HIDDEN..(i + 1) * HIDDEN], *x, &base_back);
            }
            error
        }
        Lesson::Bid { input, target } => {
            let genes = &genes[PLAY_GENES..];
            let gradient = &mut gradient[PLAY_GENES..];
            let end = BID_HIDDEN * BID;
            let mut layer = [0.0; BID_HIDDEN];
            for (i, x) in input.iter().enumerate() {
                add(&mut layer, *x, &genes[i * BID_HIDDEN..(i + 1) * BID_HIDDEN]);
            }
            let deep: f32 = layer
                .iter()
                .zip(&genes[end..])
                .map(|(s, w)| bend(*s) * w)
                .sum();
            let flat: f32 = input
                .iter()
                .zip(&genes[end + BID_HIDDEN..])
                .map(|(x, w)| x * w)
                .sum();
            let push = deep + flat - target;
            let mut back = [0.0; BID_HIDDEN];
            for h in 0..BID_HIDDEN {
                gradient[end + h] += push * bend(layer[h]);
                back[h] = push * genes[end + h] * slope(layer[h]);
            }
            add(&mut gradient[end + BID_HIDDEN..], push, input);
            for (i, x) in input.iter().enumerate() {
                add(
                    &mut gradient[i * BID_HIDDEN..(i + 1) * BID_HIDDEN],
                    *x,
                    &back,
                );
            }
            push * push
        }
    }
}

/// Points lost per play against the search, and the error of announcements.
fn exam(genes: &[f32], lessons: &[&Lesson]) -> (f32, f32) {
    let parts = parallel(THREADS, |t| {
        let mut unused = vec![0.0; GENES];
        let mut sums = [0.0f64; 4];
        for lesson in lessons.iter().skip(t).step_by(THREADS) {
            let error = f64::from(study(genes, lesson, &mut unused));
            let at = if matches!(lesson, Lesson::Play { .. }) {
                0
            } else {
                2
            };
            sums[at] += error;
            sums[at + 1] += 1.0;
        }
        sums
    });
    let sum = |i: usize| parts.iter().map(|p| p[i]).sum::<f64>();
    ((sum(0) / sum(1)) as f32, (sum(2) / sum(3)).sqrt() as f32)
}

fn train(
    genes: &mut [f32],
    lessons: &[&Lesson],
    epochs: usize,
    top_rate: f32,
    rng: &mut fastrand::Rng,
) {
    const BATCH: usize = 4096;
    let (mut speed, mut spread) = (vec![0.0f32; GENES], vec![0.0f32; GENES]);
    let mut order: Vec<usize> = (0..lessons.len()).collect();
    let steps = epochs * lessons.len().div_ceil(BATCH);
    let mut time = 0;
    for _ in 0..epochs {
        rng.shuffle(&mut order);
        for batch in order.chunks(BATCH) {
            let frozen: &[f32] = genes;
            let parts = parallel(THREADS, |t| {
                let mut gradient = vec![0.0; GENES];
                for i in batch.iter().skip(t).step_by(THREADS) {
                    study(frozen, lessons[*i], &mut gradient);
                }
                gradient
            });
            time += 1;
            let rate = top_rate * (1.0 - 0.98 * time as f32 / steps as f32);
            for g in 0..GENES {
                let slope = parts.iter().map(|p| p[g]).sum::<f32>() / batch.len() as f32;
                speed[g] = 0.9 * speed[g] + 0.1 * slope;
                spread[g] = 0.999 * spread[g] + 0.001 * slope * slope;
                let fast = speed[g] / (1.0 - 0.9f32.powi(time));
                let wide = spread[g] / (1.0 - 0.999f32.powi(time));
                genes[g] -= rate * fast / (wide.sqrt() + 1e-8);
            }
        }
    }
}

/// `lab train <first net or -> <new net> <epochs> <rate> <exam file> <lesson files>…`
pub fn teach(args: &[String]) {
    let mut rng = fastrand::Rng::with_seed(4711);
    let mut genes: Vec<f32> = if args[0] == "-" {
        (0..GENES).map(|_| normal(&mut rng) * 0.2).collect()
    } else {
        Net::from_bytes(&fs::read(&args[0]).expect("net")).genes
    };
    let epochs: usize = args[2].parse().expect("epochs");
    let rate: f32 = args[3].parse().expect("rate");
    let study_all = |files: &[String]| {
        let notes = load(files);
        parallel(notes.len(), |i| notes[i].lesson())
    };
    let exams = study_all(&args[4..5]);
    let exams: Vec<&Lesson> = exams.iter().collect();
    let lessons = study_all(&args[5..]);
    let lessons: Vec<&Lesson> = lessons.iter().collect();
    let start = Instant::now();
    let before = exam(&genes, &exams);
    train(&mut genes, &lessons, epochs, rate, &mut rng);
    let after = exam(&genes, &exams);
    fs::write(&args[1], Net::new(genes).to_bytes()).expect("save");
    println!(
        "{} lessons, play {:.4} -> {:.4}, bid {:.3} -> {:.3}, {}s",
        lessons.len(),
        before.0,
        after.0,
        before.1,
        after.1,
        start.elapsed().as_secs()
    );
}
