//! Expert iteration. The search plays against itself and writes down what it
//! thought about every choice. The network learns to see that at a glance, and
//! the next, better search thinks with the new network.
use crate::evolve::{THREADS, normal, parallel};
use aufzug::bot::{BEST, Skill, think};
use aufzug::brain::{Brain, Mind};
use aufzug::game::{Game, Move, Phase};
use aufzug::net::{
    BID, BID_HIDDEN, CARD, GENES, HIDDEN, Net, PLAY_GENES, STATE, bend, look_at, weigh,
};
use std::{fs, path::Path, time::Instant};

/// Differences of about this many points make a choice clearly better.
const SHARPNESS: f32 = 1.0;

enum Lesson {
    Play {
        state: [f32; STATE],
        cards: Vec<[f32; CARD]>,
        target: Vec<f32>,
    },
    Bid {
        input: [f32; BID],
        target: f32,
    },
}

fn lessons(mind: &(impl Mind + Sync), skill: Skill, matches: usize, seed: u64) -> Vec<Lesson> {
    let all = parallel(matches, |i| {
        let mut rng = fastrand::Rng::with_seed(seed.wrapping_add(i as u64 * 104_729));
        let mut game = Game::new(rng.fork());
        let mut notes = Vec::new();
        while game.phase != Phase::GameOver {
            if !matches!(game.phase, Phase::Bidding | Phase::Playing) {
                game.advance();
                continue;
            }
            let thought = think(&game, skill, mind, &mut rng);
            let mut action = thought.action;
            if !thought.values.is_empty() {
                let top = thought.values.iter().copied().fold(f32::MIN, f32::max);
                if let Move::Bid(bid) = action {
                    let best = thought.values.iter().position(|v| *v == top).unwrap_or(0);
                    let hand = thought.round.hands[game.turn];
                    notes.push(Lesson::Bid {
                        input: weigh(hand, thought.trump_card, thought.place, thought.sum),
                        target: f32::from(thought.choices[best]),
                    });
                    // Some odd announcements, so that the network sees such rounds too.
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
                } else {
                    let mut state = [0.0; STATE];
                    let mut cards = Vec::new();
                    look_at(&thought.round, &mut state, |_, input| cards.push(*input));
                    let mut target: Vec<f32> = thought
                        .values
                        .iter()
                        .map(|v| ((v - top) / SHARPNESS).exp())
                        .collect();
                    let sum: f32 = target.iter().sum();
                    target.iter_mut().for_each(|t| *t /= sum);
                    notes.push(Lesson::Play {
                        state,
                        cards,
                        target,
                    });
                    if rng.f32() < 0.05 {
                        let legal = game.legal(game.turn);
                        action = Move::Play(legal[rng.usize(..legal.len())]);
                    }
                }
            }
            game.act(action).expect("allowed move");
        }
        notes
    });
    all.into_iter().flatten().collect()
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
            target,
        } => {
            let split = HIDDEN * STATE;
            let end = HIDDEN * (STATE + CARD);
            let mut base = [0.0; HIDDEN];
            for (i, x) in state.iter().enumerate() {
                add(&mut base, *x, &genes[i * HIDDEN..(i + 1) * HIDDEN]);
            }
            let mut layers = Vec::with_capacity(cards.len());
            let mut values = Vec::with_capacity(cards.len());
            for input in cards {
                let mut layer = base;
                for (i, x) in input.iter().enumerate() {
                    let at = split + i * HIDDEN;
                    add(&mut layer, *x, &genes[at..at + HIDDEN]);
                }
                let out = &genes[end..PLAY_GENES];
                let deep: f32 = layer.iter().zip(out).map(|(s, w)| bend(*s) * w).sum();
                let flat: f32 = input.iter().zip(&out[HIDDEN..]).map(|(x, w)| x * w).sum();
                values.push(deep + flat);
                layers.push(layer);
            }
            let top = values.iter().copied().fold(f32::MIN, f32::max);
            let sum: f32 = values.iter().map(|v| (v - top).exp()).sum();
            let mut error = 0.0;
            let mut base_back = [0.0; HIDDEN];
            for ((input, layer), (value, target)) in
                cards.iter().zip(&layers).zip(values.iter().zip(target))
            {
                let chance = (value - top).exp() / sum;
                error -= target * ((chance.max(1e-9)).ln() - target.max(1e-9).ln());
                let push = chance - target;
                let mut back = [0.0; HIDDEN];
                for h in 0..HIDDEN {
                    gradient[end + h] += push * bend(layer[h]);
                    back[h] = push * genes[end + h] * slope(layer[h]);
                    base_back[h] += back[h];
                }
                add(&mut gradient[end + HIDDEN..PLAY_GENES], push, input);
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

/// Average error of plays and of announcements.
fn exam(genes: &[f32], lessons: &[Lesson]) -> (f32, f32) {
    let mut unused = vec![0.0; GENES];
    let (mut play, mut plays, mut bid, mut bids) = (0.0, 0.0, 0.0, 0.0);
    for lesson in lessons {
        let error = study(genes, lesson, &mut unused);
        if matches!(lesson, Lesson::Play { .. }) {
            play += error;
            plays += 1.0;
        } else {
            bid += error;
            bids += 1.0;
        }
    }
    (play / plays, (bid / bids).sqrt())
}

fn train(genes: &mut [f32], lessons: &[&Lesson], epochs: usize, rng: &mut fastrand::Rng) {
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
            let rate = 0.004 * (1.0 - 0.95 * time as f32 / steps as f32);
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

/// `lab school <folder> <first brain> <iterations> <matches> <epochs>`
pub fn run(args: &[String]) {
    let folder = Path::new(&args[0]);
    fs::create_dir_all(folder).expect("folder");
    let brain = Brain::from_bytes(&fs::read(&args[1]).expect("brain"));
    let number = |i: usize| args[i].parse::<usize>().expect("number");
    let (iterations, matches, epochs) = (number(2), number(3), number(4));
    let mut rng = fastrand::Rng::with_seed(4711);
    let mut genes: Vec<f32> = (0..GENES).map(|_| normal(&mut rng) * 0.2).collect();
    let mut library: Vec<Vec<Lesson>> = Vec::new();
    // The teacher plays for points, which mean the same in every round.
    let teacher = Skill {
        samples: 40,
        ambition: 0.0,
        ..BEST
    };
    let start = Instant::now();
    for iteration in 1..=iterations {
        let seed = rng.u64(..);
        let mut notes = if iteration == 1 {
            let first = Skill {
                trust: 0.0,
                ..teacher
            };
            lessons(&brain, first, matches, seed)
        } else {
            lessons(&Net::new(genes.clone()), teacher, matches, seed)
        };
        let taught = start.elapsed().as_secs();
        let kept = notes.split_off(notes.len() / 30);
        let before = exam(&genes, &notes);
        library.push(kept);
        let recent = library.len().saturating_sub(3);
        library.drain(..recent);
        let all: Vec<&Lesson> = library.iter().flatten().collect();
        train(&mut genes, &all, epochs, &mut rng);
        let after = exam(&genes, &notes);
        let net = Net::new(genes.clone());
        fs::write(folder.join(format!("{iteration:02}.net")), net.to_bytes()).expect("save");
        println!(
            "{iteration} lessons {} play {:.4}->{:.4} bid {:.3}->{:.3} {taught}s {}s",
            all.len(),
            before.0,
            after.0,
            before.1,
            after.1,
            start.elapsed().as_secs()
        );
    }
}
