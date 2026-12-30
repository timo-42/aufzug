//! Whole matches between two kinds of bots: one challenger against three rivals.
use crate::evolve::parallel;
use crate::old_bot;
use aufzug::bot::{BEST, Skill, choose};
use aufzug::brain::Brain;
use aufzug::game::{Game, Phase, ROUNDS, SEATS};
use aufzug::net::{GENES, Net};
use std::time::Instant;

#[derive(Clone, Debug)]
enum Player {
    Old,
    New(Skill, Brain),
    Net(Skill, Net),
}

/// `old`, or `<brain file>[,samples=0][,noise=1][,forget=0.5][,misjudge=1][,blunder=0.1][,deaf]`.
fn player(text: &str) -> Player {
    if text == "old" {
        return Player::Old;
    }
    let mut parts = text.split(',');
    let bytes = std::fs::read(parts.next().expect("brain")).expect("brain file");
    let mut skill = BEST;
    for part in parts {
        let (key, value) = part.split_once('=').unwrap_or((part, "0"));
        let number: f32 = value.parse().expect("number");
        match key {
            "samples" => skill.samples = number as usize,
            "trust" => skill.trust = number,
            "pool" => skill.pool = number as usize,
            "ambition" => skill.ambition = number,
            "doubt" => skill.doubt = number,
            "envy" => skill.envy = number,
            "noise" => skill.noise = number,
            "forget" => skill.forget = number,
            "misjudge" => skill.misjudge = number,
            "blunder" => skill.blunder = number,
            "deaf" => skill.reads_bids = false,
            _ => panic!("unknown {key}"),
        }
    }
    if bytes.len() == 4 * GENES {
        Player::Net(skill, Net::from_bytes(&bytes))
    } else {
        Player::New(skill, Brain::from_bytes(&bytes))
    }
}

/// Average points per match, rival points, share of wins, hit announcements, slowest move.
fn duel(challenger: &Player, rival: &Player, matches: usize) -> [f64; 7] {
    let all = parallel(matches, |i| {
        // The same cards four times, so that every seat gets each hand once.
        let deal = (i / SEATS) as u64;
        let seat = i % SEATS;
        let mut game = Game::new(fastrand::Rng::with_seed(deal + 1000));
        let mut rng = fastrand::Rng::with_seed(i as u64 + 77);
        let (mut time, mut moves, mut slowest) = (0.0, 0.0, 0.0f64);
        while game.phase != Phase::GameOver {
            if !matches!(game.phase, Phase::Bidding | Phase::Playing) {
                game.advance();
                continue;
            }
            let own = game.turn == seat;
            let start = Instant::now();
            match if own { challenger } else { rival } {
                Player::Net(skill, net) => {
                    let action = choose(&game, *skill, net, &mut rng);
                    game.act(action).expect("allowed move");
                }
                Player::Old => old_bot::act(&mut game, &mut rng),
                Player::New(skill, brain) => {
                    let action = choose(&game, *skill, brain, &mut rng);
                    game.act(action).expect("allowed move");
                }
            }
            if own {
                let spent = start.elapsed().as_secs_f64() * 1000.0;
                time += spent;
                moves += 1.0;
                slowest = slowest.max(spent);
            }
        }
        let scores = game.scores();
        let top = scores.iter().max().copied().unwrap_or(0);
        let winners = scores.iter().filter(|s| **s == top).count() as f64;
        let win = if scores[seat] == top {
            1.0 / winners
        } else {
            0.0
        };
        let hits = game
            .history
            .iter()
            .filter(|r| r.seats[seat].bid == r.seats[seat].won)
            .count();
        let others = (scores.iter().sum::<i32>() - scores[seat]) as f64 / 3.0;
        [
            scores[seat] as f64,
            others,
            win,
            hits as f64 / ROUNDS as f64,
            time / moves,
            slowest,
        ]
    });
    let n = all.len() as f64;
    let mut result = [0.0; 7];
    for row in &all {
        for (sum, value) in result.iter_mut().zip(row) {
            *sum += value / n;
        }
    }
    let lead = result[0] - result[1];
    let spread: f64 = all
        .iter()
        .map(|r| (r[0] - r[1] - lead).powi(2))
        .sum::<f64>()
        / n;
    result[5] = all.iter().map(|r| r[5]).fold(0.0, f64::max);
    result[6] = (spread / n).sqrt();
    result
}

/// `lab arena <matches> <rival> <challenger> …`
pub fn run(args: &[String]) {
    let matches: usize = args[0].parse().expect("matches");
    let rival = player(&args[1]);
    println!("points rivals   lead ±err  wins  hits  ms/move slowest  player");
    for name in &args[2..] {
        let r = duel(&player(name), &rival, matches);
        let short = name.rsplit('/').next().unwrap_or(name);
        println!(
            "{:6.1} {:6.1} {:6.1} {:4.1} {:4.0}% {:4.0}% {:7.2} {:7.1}  {short}",
            r[0],
            r[1],
            r[0] - r[1],
            r[6],
            r[2] * 100.0,
            r[3] * 100.0,
            r[4],
            r[5]
        );
    }
}
