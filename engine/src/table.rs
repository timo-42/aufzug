//! One table: who sits where, when bots act, and what each seat may see.
use crate::{
    bot,
    cards::Card,
    game::{Game, Move, Phase, ROUNDS, SEATS, cards_in_round},
    net::Champion,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::VecDeque, time::Duration};

/// The strongest network from the laboratory.
const BOT_NAMES: [&str; SEATS] = ["Anton", "Berta", "Cäsar", "Dora"];
const BOT_PAUSE: Duration = Duration::from_millis(1000);
const TRICK_PAUSE: Duration = Duration::from_millis(2200);
/// The next round starts by itself if somebody forgets to confirm.
const ROUND_PAUSE: Duration = Duration::from_secs(60);
/// A bot plays for a person who has been gone this long, until they return.
const AWAY_LIMIT: Duration = Duration::from_secs(45);
const LOBBY_AWAY_LIMIT: Duration = Duration::from_secs(15);
/// A match nobody watches any more is dropped.
const ABANDONED_LIMIT: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    Sit {
        name: String,
    },
    Leave,
    Start,
    Bid {
        bid: usize,
    },
    Play {
        card: Card,
    },
    /// Confirms the round result.
    Ready,
    /// Ends the match and returns to the lobby.
    Stop,
}

#[derive(Debug)]
struct Person {
    token: String,
    name: String,
    connection: u64,
    away_since: Option<Duration>,
    ready: bool,
    bot_plays: bool,
}

/// Times count from any fixed start, because a browser has no system clock for `Instant`.
#[derive(Debug)]
pub struct Table {
    people: [Option<Person>; SEATS],
    game: Option<Game>,
    /// When a bot acts, or when a finished trick or round is cleared.
    next_step: Duration,
    last_company: Duration,
    rng: fastrand::Rng,
    net: Champion,
    /// How much the bots think, see `Skill::effort`.
    pub effort: usize,
    /// The luck of the bots in this match. It depends on the number of moves
    /// only, so a repeated match goes on in the same way.
    bot_seed: u64,
    /// Every move of the bots in this match.
    pub bot_moves: Vec<Move>,
    /// Moves to repeat instead of thinking again.
    pub known_moves: VecDeque<Move>,
}

impl Table {
    pub fn new(now: Duration, rng: fastrand::Rng) -> Self {
        Self {
            people: Default::default(),
            game: None,
            next_step: now,
            last_company: now,
            rng,
            net: Champion::new(),
            effort: bot::BEST.effort,
            bot_seed: 0,
            bot_moves: Vec::new(),
            known_moves: VecDeque::new(),
        }
    }

    fn seat_of(&self, token: &str) -> Option<usize> {
        self.people
            .iter()
            .position(|p| p.as_ref().is_some_and(|p| p.token == token))
    }

    /// A returning browser takes its seat back from any older connection.
    pub fn connect(&mut self, token: &str, connection: u64) {
        if let Some(person) = self.person(token) {
            person.connection = connection;
            person.away_since = None;
            person.bot_plays = false;
        }
    }

    pub fn disconnect(&mut self, token: &str, connection: u64, now: Duration) {
        if let Some(person) = self.person(token)
            && person.connection == connection
        {
            person.away_since = Some(now);
        }
    }

    /// Whether the same browser took this seat over in another tab.
    pub fn replaced(&self, token: &str, connection: u64) -> bool {
        self.people
            .iter()
            .flatten()
            .any(|p| p.token == token && p.connection != connection)
    }

    fn person(&mut self, token: &str) -> Option<&mut Person> {
        self.people.iter_mut().flatten().find(|p| p.token == token)
    }

    /// An empty seat, or else one whose owner has been away for long.
    fn free_seat(&self) -> Option<usize> {
        let empty = self.people.iter().position(Option::is_none);
        empty.or_else(|| {
            self.people
                .iter()
                .position(|p| p.as_ref().is_some_and(|p| p.bot_plays))
        })
    }

    /// Applies one command. Commands that the rules do not allow are refused.
    pub fn command(
        &mut self,
        token: &str,
        connection: u64,
        command: Command,
        now: Duration,
    ) -> Result<(), &'static str> {
        if let Command::Sit { name } = &command {
            let name = name.clone();
            if let Some(person) = self.person(token) {
                person.name = name;
                return Ok(());
            }
            let seat = self.free_seat().ok_or("All four seats are taken.")?;
            self.people[seat] = Some(Person {
                token: token.to_owned(),
                name,
                connection,
                away_since: None,
                ready: false,
                bot_plays: false,
            });
            return Ok(());
        }
        let seat = self.seat_of(token).ok_or("Take a seat first.")?;
        match command {
            Command::Sit { .. } => {}
            Command::Leave => self.people[seat] = None,
            Command::Start => {
                if self
                    .game
                    .as_ref()
                    .is_some_and(|game| game.phase != Phase::GameOver)
                {
                    return Err("The match is already running.");
                }
                self.game = Some(Game::new(self.rng.fork()));
                self.bot_seed = self.rng.u64(..);
                self.bot_moves.clear();
                self.schedule(now);
            }
            Command::Bid { bid } => {
                self.running()?.bid(seat, bid)?;
                self.schedule(now);
            }
            Command::Play { card } => {
                self.running()?.play(seat, card)?;
                self.schedule(now);
            }
            Command::Ready => {
                if let Some(person) = &mut self.people[seat] {
                    person.ready = true;
                }
            }
            Command::Stop => self.game = None,
        }
        Ok(())
    }

    fn running(&mut self) -> Result<&mut Game, &'static str> {
        self.game.as_mut().ok_or("No match is running.")
    }

    fn schedule(&mut self, now: Duration) {
        let pause = match self.game.as_ref().map(|game| game.phase) {
            Some(Phase::TrickEnd) => TRICK_PAUSE,
            Some(Phase::RoundEnd) => ROUND_PAUSE,
            _ => BOT_PAUSE,
        };
        self.next_step = now + pause;
        for person in self.people.iter_mut().flatten() {
            person.ready = false;
        }
    }

    fn away_for(person: &Person, now: Duration) -> Duration {
        person
            .away_since
            .map_or(Duration::ZERO, |since| now.saturating_sub(since))
    }

    /// Lets time pass. Returns whether anything visible changed.
    pub fn tick(&mut self, now: Duration) -> bool {
        let mut changed = false;
        if self.people.iter().flatten().any(|p| p.away_since.is_none()) {
            self.last_company = now;
        }
        let abandoned = now.saturating_sub(self.last_company);
        if self.game.is_some() && abandoned >= ABANDONED_LIMIT {
            self.game = None;
            changed = true;
        }
        if self.game.is_none() {
            for seat in &mut self.people {
                if seat
                    .as_ref()
                    .is_some_and(|p| Self::away_for(p, now) >= LOBBY_AWAY_LIMIT)
                {
                    *seat = None;
                    changed = true;
                }
            }
            return changed;
        }
        for person in self.people.iter_mut().flatten() {
            if !person.bot_plays && Self::away_for(person, now) >= AWAY_LIMIT {
                person.bot_plays = true;
                changed = true;
            }
        }
        // The match waits while nobody is there.
        if !abandoned.is_zero() {
            return changed;
        }
        let everybody_ready = self
            .people
            .iter()
            .flatten()
            .all(|p| p.ready || p.away_since.is_some());
        let due = now >= self.next_step;
        let Some(game) = &mut self.game else {
            return changed;
        };
        let bot_turn = self.people[game.turn].as_ref().is_none_or(|p| p.bot_plays);
        match game.phase {
            Phase::Bidding | Phase::Playing if bot_turn && due => {
                let known = self.known_moves.pop_front();
                let action = known.unwrap_or_else(|| {
                    let seed = self.bot_seed.wrapping_add(self.bot_moves.len() as u64);
                    let mut rng = fastrand::Rng::with_seed(seed);
                    let skill = bot::Skill {
                        effort: self.effort,
                        ..bot::BEST
                    };
                    bot::choose(game, skill, &self.net, &mut rng)
                });
                if game.act(action).is_err() {
                    // Only a damaged save holds a move against the rules.
                    self.known_moves.clear();
                    return changed;
                }
                self.bot_moves.push(action);
            }
            Phase::TrickEnd if due => game.advance(),
            Phase::RoundEnd if due || everybody_ready => game.advance(),
            _ => return changed,
        }
        self.schedule(now);
        true
    }

    /// What one browser may see. Other hands never leave the server.
    pub fn view(&self, token: &str) -> Value {
        let you = self.seat_of(token);
        let game = self.game.as_ref();
        let scores = game.map(Game::scores).unwrap_or_default();
        let seats: Vec<_> = (0..SEATS)
            .map(|seat| {
                let person = self.people[seat].as_ref();
                json!({
                    "name": person.map_or(BOT_NAMES[seat], |p| p.name.as_str()),
                    "bot": person.is_none(),
                    "away": person.is_some_and(|p| p.away_since.is_some()),
                    "bot_plays": person.is_some_and(|p| p.bot_plays),
                    "ready": person.is_some_and(|p| p.ready),
                    "score": scores[seat],
                    "bid": game.and_then(|g| g.bids[seat]),
                    "won": game.map(|g| g.won[seat]),
                    "cards": game.map(|g| g.hands[seat].len()),
                })
            })
            .collect();
        let mut view = json!({
            "type": "state",
            "you": you,
            "can_sit": you.is_none() && self.free_seat().is_some(),
            "seats": seats,
            "rounds": (0..ROUNDS).map(cards_in_round).collect::<Vec<_>>(),
            "game": null,
        });
        if let Some(game) = game {
            let your_turn = you == Some(game.turn);
            view["game"] = json!({
                "phase": game.phase,
                "round": game.round,
                "cards": game.cards(),
                "dealer": game.dealer,
                "turn": game.turn,
                "trump_card": game.trump_card,
                "forbidden_bid": game.forbidden_bid(),
                "trick": game.trick,
                "trick_winner": if game.phase == Phase::TrickEnd { game.trick_winner() } else { None },
                "last_trick": game.last_trick,
                "hand": you.map(|seat| &game.hands[seat]),
                "legal": if your_turn && game.phase == Phase::Playing { game.legal(game.turn) } else { Vec::new() },
                "history": game.history,
            });
        }
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sit(table: &mut Table, token: &str, now: Duration) {
        let name = token.to_owned();
        table
            .command(token, 1, Command::Sit { name }, now)
            .expect("free seat");
    }

    #[test]
    fn hands_are_only_sent_to_their_owner() {
        let now = Duration::ZERO;
        let mut table = Table::new(now, fastrand::Rng::with_seed(5));
        sit(&mut table, "alice", now);
        sit(&mut table, "bob", now);
        table
            .command("alice", 1, Command::Start, now)
            .expect("start");
        let (alice, bob) = (table.view("alice"), table.view("bob"));
        assert_eq!(alice["game"]["hand"].as_array().map(Vec::len), Some(3));
        assert_ne!(alice["game"]["hand"], bob["game"]["hand"]);
        assert!(table.view("guest")["game"]["hand"].is_null());
        assert!(!table.view("guest").to_string().contains("token"));
    }

    #[test]
    fn a_bot_steps_in_for_an_absent_person_until_they_return() {
        let mut now = Duration::ZERO;
        let mut table = Table::new(now, fastrand::Rng::with_seed(5));
        sit(&mut table, "alice", now);
        sit(&mut table, "bob", now);
        table
            .command("alice", 1, Command::Start, now)
            .expect("start");
        table.disconnect("bob", 1, now);
        now += Duration::from_secs(10);
        table.tick(now);
        assert_eq!(table.view("alice")["seats"][1]["bot_plays"], false);
        now += AWAY_LIMIT;
        table.tick(now);
        assert_eq!(table.view("alice")["seats"][1]["bot_plays"], true);
        table.connect("bob", 2);
        assert_eq!(table.view("bob")["you"], 1);
        assert_eq!(table.view("bob")["seats"][1]["bot_plays"], false);
        assert!(table.replaced("bob", 1));
    }

    #[test]
    fn the_match_waits_while_nobody_is_there() {
        let mut now = Duration::ZERO;
        let mut table = Table::new(now, fastrand::Rng::with_seed(5));
        sit(&mut table, "alice", now);
        table
            .command("alice", 1, Command::Start, now)
            .expect("start");
        table.tick(now);
        table.disconnect("alice", 1, now);
        now += Duration::from_secs(120);
        table.tick(now);
        let before = table.view("alice");
        now += Duration::from_secs(120);
        assert!(!table.tick(now));
        assert_eq!(before, table.view("alice"));
    }

    #[test]
    fn two_starts_after_a_match_deal_only_one_new_match() {
        let now = Duration::ZERO;
        let mut table = Table::new(now, fastrand::Rng::with_seed(5));
        sit(&mut table, "alice", now);
        sit(&mut table, "bob", now);
        table
            .command("alice", 1, Command::Start, now)
            .expect("start");
        table.game.as_mut().expect("match").phase = Phase::GameOver;
        table
            .command("alice", 1, Command::Start, now)
            .expect("rematch");
        let dealt = table.view("alice");
        assert!(table.command("bob", 1, Command::Start, now).is_err());
        assert_eq!(dealt, table.view("alice"));
    }

    #[test]
    fn a_fifth_person_watches() {
        let now = Duration::ZERO;
        let mut table = Table::new(now, fastrand::Rng::with_seed(5));
        for token in ["a", "b", "c", "d"] {
            sit(&mut table, token, now);
        }
        let name = "e".to_owned();
        assert!(table.command("e", 1, Command::Sit { name }, now).is_err());
        assert_eq!(table.view("e")["can_sit"], false);
    }
}
