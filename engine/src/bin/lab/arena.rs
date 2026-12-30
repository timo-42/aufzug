//! Whole matches between two kinds of bots: one challenger against three rivals.
use crate::evolve::parallel;
use crate::old_bot;
use aufzug::bot::{BEST, Skill, choose};
use aufzug::brain::Brain;
use aufzug::game::{Game, Phase, ROUNDS, SEATS};
use aufzug::net::{Bidder, Champion, Fast, HISTORY, Judge, Net, STATE, Team, genes_of};
use std::time::Instant;

/// The smaller networks from before.
type OldFast = Net<STATE, 32, 16>;
type OldJudge = Net<{ STATE + HISTORY }, 128, 32>;
/// The size of such a file in bytes.
const OLD_FAST: usize = 4 * genes_of(STATE, 32, 16);

#[derive(Clone, Debug)]
enum Player {
    Old,
    New(Skill, Brain),
    Net(Skill, Champion),
    Small(Skill, Team<OldFast, OldJudge>),
    Fast(Skill, Fast),
}

/// `old`, or `<brain file>[,effort=0][,noise=1][,forget=0.5][,misjudge=1][,blunder=0.1][,deaf]`.
fn player(text: &str) -> Player {
    if text == "old" {
        return Player::Old;
    }
    let mut parts = text.split(',');
    let file = parts.next().expect("brain");
    let mut skill = BEST;
    for part in parts {
        let (key, value) = part.split_once('=').unwrap_or((part, "0"));
        let number: f32 = value.parse().expect("number");
        match key {
            "effort" => skill.effort = number as usize,
            "crowd" => skill.crowd = number as usize,
            "trust" => skill.trust = number,
            "pool" => skill.pool = number as usize,
            "ambition" => skill.ambition = number,
            "doubt" => skill.doubt = number,
            "envy" => skill.envy = number,
            "instinct" => skill.instinct = number,
            "wobble" => skill.wobble = number,
            "slip" => skill.slip = number,
            "sure" => skill.sure = number,
            "noise" => skill.noise = number,
            "forget" => skill.forget = number,
            "misjudge" => skill.misjudge = number,
            "blunder" => skill.blunder = number,
            "deaf" => skill.reads_bids = false,
            _ => panic!("unknown {key}"),
        }
    }
    if file.contains(".net/") {
        let files: Vec<Vec<u8>> = file.split('/').map(read).collect();
        if files[0].len() != OLD_FAST {
            return Player::Net(skill, champion(file));
        }
        Player::Small(
            skill,
            Team {
                fast: OldFast::from_bytes(&files[0]),
                judge: OldJudge::from_bytes(&files[1]),
                bidder: Bidder::from_bytes(&files[2]),
            },
        )
    } else if file.ends_with(".net") {
        Player::Fast(skill, Fast::from_bytes(&read(file)))
    } else {
        Player::New(skill, Brain::from_bytes(&read(file)))
    }
}

fn read(file: &str) -> Vec<u8> {
    std::fs::read(file).expect("net")
}

/// Three networks: `<fast>/<judge>/<bidder>`.
pub fn champion(files: &str) -> Champion {
    let files: Vec<&str> = files.split('/').collect();
    Champion {
        fast: Fast::from_bytes(&read(files[0])),
        judge: Judge::from_bytes(&read(files[1])),
        bidder: Bidder::from_bytes(&read(files[2])),
    }
}

/// Average points per match, rival points, share of wins, hit announcements, slowest move.
fn duel(challenger: &Player, rivals: &[Player], matches: usize) -> [f64; 7] {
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
            let left = (game.turn + SEATS - seat) % SEATS;
            let player = match left {
                0 => challenger,
                // Rivals of several kinds take turns next to the challenger.
                _ => &rivals[(left + i / SEATS) % rivals.len()],
            };
            match player {
                Player::Fast(skill, net) => {
                    let action = choose(&game, *skill, net, &mut rng);
                    game.act(action).expect("allowed move");
                }
                Player::Net(skill, net) => {
                    let action = choose(&game, *skill, net, &mut rng);
                    game.act(action).expect("allowed move");
                }
                Player::Small(skill, net) => {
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

/// `lab arena <matches> <rival>[+<rival>…] <challenger> …`
pub fn run(args: &[String]) {
    let matches: usize = args[0].parse().expect("matches");
    let rivals: Vec<Player> = args[1].split('+').map(player).collect();
    println!("points rivals   lead ±err  wins  hits  ms/move slowest  player");
    for name in &args[2..] {
        let r = duel(&player(name), &rivals, matches);
        let short = name;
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
