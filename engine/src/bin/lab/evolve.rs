//! Evolution strategy. Every generation, small mutations of the champion play the
//! same cards against the champion and its ancestors. The champion then moves
//! towards the mutations that did well.
use aufzug::brain::{Brain, GENES, deal, play_round};
use aufzug::game::{ROUNDS, SEATS, cards_in_round};
use std::{fs, path::Path, time::Instant};

pub const THREADS: usize = 22;
const PAIRS: usize = 100;
const ROUNDS_EACH: usize = 1900;

/// Runs `job` for every number below `count` on all threads.
pub fn parallel<T: Send>(count: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut all: Vec<(usize, T)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..THREADS.min(count))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= count {
                            return done;
                        }
                        done.push((i, job(i)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("worker"))
            .collect()
    });
    all.sort_by_key(|(i, _)| *i);
    all.into_iter().map(|(_, value)| value).collect()
}

pub fn normal(rng: &mut fastrand::Rng) -> f32 {
    (-2.0 * (1.0 - rng.f32()).ln()).sqrt() * (std::f32::consts::TAU * rng.f32()).cos()
}

/// Points per round of `player` above the average of three `rivals`.
pub fn lead(player: &Brain, rivals: &Brain, rounds: usize, seed: u64) -> f32 {
    let mut total = 0.0;
    for i in 0..rounds {
        let mut rng = fastrand::Rng::with_seed(seed.wrapping_add(i as u64 * 7919));
        let (round, trump_card) = deal(cards_in_round(i % ROUNDS), rng.usize(..SEATS), &mut rng);
        let seat = rng.usize(..SEATS);
        let brains = std::array::from_fn(|s| if s == seat { player } else { rivals });
        let points = play_round(round, trump_card, brains);
        let sum: i32 = points.iter().sum();
        total += points[seat] as f32 - (sum - points[seat]) as f32 / 3.0;
    }
    total / rounds as f32
}

pub fn run(args: &[String]) {
    let folder = Path::new(&args[0]);
    let generations: usize = args[1].parse().expect("generations");
    fs::create_dir_all(folder).expect("folder");
    let mut rng = fastrand::Rng::with_seed(20261230);
    // The first generation knows nothing: its brain is random.
    let mut genes: Vec<f32> = (0..GENES).map(|_| normal(&mut rng) * 0.15).collect();
    let (mut speed, mut spread) = (vec![0.0f32; GENES], vec![0.0f32; GENES]);
    let mut ancestors = vec![Brain::new(genes.clone())];
    let start = Instant::now();
    for generation in 0..=generations {
        if generation % 25 == 0 {
            let brain = Brain::new(genes.clone());
            fs::write(
                folder.join(format!("{generation:05}.brain")),
                brain.to_bytes(),
            )
            .expect("save");
            let checks = parallel(THREADS, |i| {
                let seed = 1 << 40 | (i as u64) << 30;
                let back = ancestors.len().saturating_sub(4);
                (
                    lead(&brain, &ancestors[0], 5000, seed),
                    lead(&brain, &ancestors[back], 5000, seed),
                )
            });
            let n = checks.len() as f32;
            println!(
                "{generation} {:.2} {:.3} {:.0}s",
                checks.iter().map(|c| c.0).sum::<f32>() / n,
                checks.iter().map(|c| c.1).sum::<f32>() / n,
                start.elapsed().as_secs_f32()
            );
            ancestors.push(brain);
        }
        let progress = generation as f32 / generations.max(1) as f32;
        let step = 0.03 * (1.0 - 0.9 * progress);
        let sigma = 0.08 * (1.0 - 0.6 * progress);
        // Mostly the present champion, sometimes a recent ancestor.
        let rival = if generation % 4 == 3 {
            let recent = ancestors.len().min(12);
            ancestors[ancestors.len() - 1 - rng.usize(..recent)].clone()
        } else {
            Brain::new(genes.clone())
        };
        let seed = rng.u64(..);
        let results = parallel(PAIRS, |pair| {
            let mut rng =
                fastrand::Rng::with_seed(seed ^ (pair as u64 + 1).wrapping_mul(0x9e37_79b9));
            let noise: Vec<f32> = (0..GENES).map(|_| normal(&mut rng)).collect();
            let mutant = |sign: f32| {
                Brain::new(
                    genes
                        .iter()
                        .zip(&noise)
                        .map(|(g, n)| g + sign * sigma * n)
                        .collect(),
                )
            };
            let up = lead(&mutant(1.0), &rival, ROUNDS_EACH, seed);
            let down = lead(&mutant(-1.0), &rival, ROUNDS_EACH, seed);
            (noise, up, down)
        });
        // Only the order of the mutants counts, not how far they are apart.
        let mut order: Vec<(f32, usize, f32)> = results
            .iter()
            .enumerate()
            .flat_map(|(i, (_, up, down))| [(*up, i, 1.0), (*down, i, -1.0)])
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut push = vec![0.0f32; PAIRS];
        for (rank, (_, i, sign)) in order.iter().enumerate() {
            push[*i] += sign * (rank as f32 / (order.len() - 1) as f32 - 0.5);
        }
        let time = (generation + 1) as i32;
        for g in 0..GENES {
            let sum: f32 = results
                .iter()
                .zip(&push)
                .map(|((noise, ..), p)| noise[g] * p)
                .sum();
            let gradient = sum / (PAIRS as f32) - 0.0005 * genes[g];
            speed[g] = 0.9 * speed[g] + 0.1 * gradient;
            spread[g] = 0.99 * spread[g] + 0.01 * gradient * gradient;
            let fast = speed[g] / (1.0 - 0.9f32.powi(time));
            let wide = spread[g] / (1.0 - 0.99f32.powi(time));
            genes[g] += step * fast / (wide.sqrt() + 1e-8);
        }
    }
}
