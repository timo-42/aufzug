//! Expert iteration. The search plays against itself and writes down what it
//! thought about every choice. The network learns to see that at a glance, and
//! the next, better search thinks with the new network.
use crate::evolve::{THREADS, normal, parallel};
use crate::old_bot;
use aufzug::bot::{BEST, Skill, choose, think};
use aufzug::brain::{Brain, Mind, Round};
use aufzug::game::{Game, Move, Phase, SEATS};
use aufzug::net::{
    BID, BID_HIDDEN, BIDS, CARD, Champion, HISTORY, Net, STATE, bend, genes_of, look_at,
    play_genes, remember, weigh, weigh_bids,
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
        out.extend(r.played.iter().flat_map(|set| set.to_le_bytes()));
        out.extend(r.bids.map(|x| x as u8));
        out.extend(r.won.map(|x| x as u8));
        out.extend(r.void.map(u8::from));
        out.extend([
            r.turn as u8,
            r.on_table as u8,
            r.best as u8,
            r.best_seat as u8 | (r.first as u8) << 4,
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
        let mut played = [0; SEATS];
        for set in &mut played {
            *set = u64::from_le_bytes(take(from)?);
        }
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
                played,
                first: usize::from(best_seat >> 4),
                bids,
                won,
                turn: usize::from(turn),
                on_table: usize::from(on_table),
                best: best as i8,
                best_seat: usize::from(best_seat & 15),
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

    fn lesson<const TABLE: usize>(&self) -> Lesson {
        if let (true, Some((place, _))) = (TABLE == BIDS, self.bidding) {
            let mut state = [0.0; TABLE];
            let place = usize::from(place);
            let cards = weigh_bids(
                &self.round,
                self.trump_card,
                place,
                &self.choices,
                &mut state,
            );
            return Lesson::Play {
                state: (0..).zip(state).filter(|(_, x)| *x != 0.0).collect(),
                cards,
                worth: self.values.clone(),
            };
        }
        if let Some((place, sum)) = self.bidding {
            let top = self.top();
            let best = self.values.iter().position(|v| *v == top).unwrap_or(0);
            let hand = self.round.hands[self.round.turn];
            return Lesson::Bid {
                input: weigh(hand, self.trump_card, usize::from(place), i32::from(sum)),
                target: f32::from(self.choices[best]),
            };
        }
        let mut state = [0.0; TABLE];
        let (plain, history) = state.split_first_chunk_mut::<STATE>().expect("inputs");
        if !history.is_empty() {
            remember(&self.round, history);
        }
        let mut cards = Vec::new();
        look_at(&self.round, plain, |_, input| cards.push(*input));
        assert_eq!(cards.len(), self.values.len());
        Lesson::Play {
            state: (0..).zip(state).filter(|(_, x)| *x != 0.0).collect(),
            cards,
            worth: self.values.clone(),
        }
    }
}

enum Lesson {
    Play {
        /// Inputs that are not zero.
        state: Vec<(u8, f32)>,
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

/// Somebody at the training table.
#[derive(Clone, Copy)]
enum Guest<'a> {
    /// Learns and searches.
    Pupil(&'a Champion),
    /// Plays by instinct, with random errors of this many points.
    Net(&'a Champion, f32),
    Brain(&'a Brain, f32),
    /// The simple bot by hand. The search takes it for the brain given here.
    Old(&'a Brain),
}

impl Mind for Guest<'_> {
    fn slip(&self) -> Option<f32> {
        match self {
            Guest::Pupil(_) => None,
            Guest::Net(_, slip) | Guest::Brain(_, slip) => Some(slip.max(0.3)),
            Guest::Old(_) => Some(2.0),
        }
    }

    fn values(&self, round: &Round, look: impl FnMut(u8, f32)) {
        match self {
            Guest::Pupil(net) | Guest::Net(net, _) => net.values(round, look),
            Guest::Brain(brain, _) | Guest::Old(brain) => brain.values(round, look),
        }
    }

    fn judge(&self, round: &Round, look: impl FnMut(u8, f32)) {
        match self {
            Guest::Pupil(net) | Guest::Net(net, _) => net.judge(round, look),
            Guest::Brain(brain, _) | Guest::Old(brain) => brain.values(round, look),
        }
    }

    fn judge_bids(
        &self,
        round: &Round,
        trump_card: u8,
        place: usize,
        bids: &[u8],
        look: impl FnMut(u8, f32),
    ) {
        match self {
            Guest::Pupil(net) | Guest::Net(net, _) => {
                net.judge_bids(round, trump_card, place, bids, look);
            }
            Guest::Brain(brain, _) | Guest::Old(brain) => {
                brain.judge_bids(round, trump_card, place, bids, look);
            }
        }
    }

    fn expect(&self, hand: u64, trump_card: u8, place: usize, sum: i32) -> f32 {
        match self {
            Guest::Pupil(net) | Guest::Net(net, _) => net.expect(hand, trump_card, place, sum),
            Guest::Brain(brain, _) | Guest::Old(brain) => {
                brain.expect(hand, trump_card, place, sum)
            }
        }
    }
}

impl Guest<'_> {
    /// Moves by instinct with this guest's errors.
    fn act(self, game: &mut Game, rng: &mut fastrand::Rng) {
        let slip = match self {
            Guest::Old(_) => return old_bot::act(game, rng),
            Guest::Net(_, slip) | Guest::Brain(_, slip) => slip,
            Guest::Pupil(_) => 0.0,
        };
        let skill = Skill {
            effort: 0,
            slip,
            ..BEST
        };
        let action = choose(game, skill, &self, rng);
        game.act(action).expect("allowed move");
    }
}

/// `lab collect <net> <file> <matches> <effort> <seed> <brains>…`: writes down thoughts.
/// The last brain should be the best one.
pub fn collect(args: &[String]) {
    let net = crate::arena::champion(&args[0]);
    let brains: Vec<Brain> = args[5..]
        .iter()
        .map(|file| Brain::from_bytes(&fs::read(file).expect("brain")))
        .collect();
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
        let last = &brains[brains.len() - 1];
        let mut guests = [Guest::Pupil(&net); SEATS];
        // One person and three bots, as in the game. Sometimes two people.
        let people = if rng.u32(..5) == 0 { 2 } else { 1 };
        for guest in &mut guests[..people] {
            *guest = match rng.u32(1..20) {
                1..4 => Guest::Pupil(&net),
                4..7 => Guest::Net(&net, 0.0),
                7..12 => Guest::Net(&net, 0.5 + 3.5 * rng.f32()),
                12..17 => Guest::Brain(&brains[rng.usize(..brains.len())], 2.0 * rng.f32()),
                _ => Guest::Old(last),
            };
        }
        rng.shuffle(&mut guests);
        let mut out = Vec::new();
        let mut count = 0;
        while game.phase != Phase::GameOver {
            if !matches!(game.phase, Phase::Bidding | Phase::Playing) {
                game.advance();
                continue;
            }
            if !matches!(guests[game.turn], Guest::Pupil(_)) {
                guests[game.turn].act(&mut game, &mut rng);
                continue;
            }
            let thought = think(&game, skill, guests.each_ref(), &mut rng);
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
fn study<const TABLE: usize, const HIDDEN: usize, const DEEP: usize>(
    genes: &[f32],
    lesson: &Lesson,
    gradient: &mut [f32],
) -> f32 {
    match lesson {
        Lesson::Play {
            state,
            cards,
            worth,
        } => {
            let split = HIDDEN * TABLE;
            let end = HIDDEN * (TABLE + CARD);
            let mut base = [0.0; HIDDEN];
            for &(i, ref x) in state {
                let i = usize::from(i);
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
                let ends = &genes[out..play_genes(TABLE, HIDDEN, DEEP)];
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
                add(
                    &mut gradient[out + DEEP..play_genes(TABLE, HIDDEN, DEEP)],
                    push,
                    input,
                );
                for (i, x) in input.iter().enumerate() {
                    let at = split + i * HIDDEN;
                    add(&mut gradient[at..at + HIDDEN], *x, &back);
                }
            }
            for &(i, ref x) in state {
                let i = usize::from(i);
                add(&mut gradient[i * HIDDEN..(i + 1) * HIDDEN], *x, &base_back);
            }
            error
        }
        Lesson::Bid { input, target } => {
            let genes = &genes[play_genes(TABLE, HIDDEN, DEEP)..];
            let gradient = &mut gradient[play_genes(TABLE, HIDDEN, DEEP)..];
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
fn exam<const TABLE: usize, const HIDDEN: usize, const DEEP: usize>(
    genes: &[f32],
    lessons: &[&Lesson],
) -> (f32, f32) {
    let parts = parallel(THREADS, |t| {
        let mut unused = vec![0.0; genes_of(TABLE, HIDDEN, DEEP)];
        let mut sums = [0.0f64; 4];
        for lesson in lessons.iter().skip(t).step_by(THREADS) {
            let error = f64::from(study::<TABLE, HIDDEN, DEEP>(genes, lesson, &mut unused));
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

fn train<const TABLE: usize, const HIDDEN: usize, const DEEP: usize>(
    genes: &mut [f32],
    lessons: &[&Lesson],
    epochs: usize,
    top_rate: f32,
    rng: &mut fastrand::Rng,
) {
    const BATCH: usize = 4096;
    let (mut speed, mut spread) = (
        vec![0.0f32; genes_of(TABLE, HIDDEN, DEEP)],
        vec![0.0f32; genes_of(TABLE, HIDDEN, DEEP)],
    );
    let mut order: Vec<usize> = (0..lessons.len()).collect();
    let steps = epochs * lessons.len().div_ceil(BATCH);
    let mut time = 0;
    for _ in 0..epochs {
        rng.shuffle(&mut order);
        for batch in order.chunks(BATCH) {
            let frozen: &[f32] = genes;
            let parts = parallel(THREADS, |t| {
                let mut gradient = vec![0.0; genes_of(TABLE, HIDDEN, DEEP)];
                for i in batch.iter().skip(t).step_by(THREADS) {
                    study::<TABLE, HIDDEN, DEEP>(frozen, lessons[*i], &mut gradient);
                }
                gradient
            });
            time += 1;
            let rate = top_rate * (1.0 - 0.98 * time as f32 / steps as f32);
            for g in 0..genes_of(TABLE, HIDDEN, DEEP) {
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

/// `lab train <fast, judge or bidder> <first net or -> <new net> <epochs> <rate> <exam file> <lesson files>…`
pub fn teach(args: &[String]) {
    if args[0] == "judge" {
        teach_net::<{ STATE + HISTORY }, 256, 32>(&args[1..]);
    } else if args[0] == "bidder" {
        teach_net::<BIDS, 128, 32>(&args[1..]);
    } else {
        teach_net::<STATE, 64, 16>(&args[1..]);
    }
}

fn teach_net<const TABLE: usize, const HIDDEN: usize, const DEEP: usize>(args: &[String]) {
    let mut rng = fastrand::Rng::with_seed(4711);
    let mut genes: Vec<f32> = if args[0] == "-" {
        (0..genes_of(TABLE, HIDDEN, DEEP))
            .map(|_| normal(&mut rng) * 0.2)
            .collect()
    } else {
        Net::<TABLE, HIDDEN, DEEP>::from_bytes(&fs::read(&args[0]).expect("net")).genes
    };
    let epochs: usize = args[2].parse().expect("epochs");
    let rate: f32 = args[3].parse().expect("rate");
    let study_all = |files: &[String]| {
        let mut notes = load(files);
        notes.retain(|note| TABLE != BIDS || note.bidding.is_some());
        parallel(notes.len(), |i| notes[i].lesson::<TABLE>())
    };
    let exams = study_all(&args[4..5]);
    let exams: Vec<&Lesson> = exams.iter().collect();
    let lessons = study_all(&args[5..]);
    let lessons: Vec<&Lesson> = lessons.iter().collect();
    let start = Instant::now();
    let before = exam::<TABLE, HIDDEN, DEEP>(&genes, &exams);
    train::<TABLE, HIDDEN, DEEP>(&mut genes, &lessons, epochs, rate, &mut rng);
    let after = exam::<TABLE, HIDDEN, DEEP>(&genes, &exams);
    fs::write(&args[1], Net::<TABLE, HIDDEN, DEEP>::new(genes).to_bytes()).expect("save");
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

/// `lab pack <champion> <folder>`: writes the three networks for the game.
pub fn pack(args: &[String]) {
    let team = crate::arena::champion(&args[0]);
    let save = |name: &str, bytes: Vec<u8>| {
        fs::write(format!("{}/{name}.net", args[1]), bytes).expect("save");
    };
    save("fast", team.fast.pack());
    save("judge", team.judge.pack());
    save("bidder", team.bidder.pack());
}
