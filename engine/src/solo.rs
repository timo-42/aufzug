//! A table for one person that runs inside the browser page, without a server.
use crate::game::Move;
use crate::table::{Command, Table};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

const PLAYER: &str = "player";
const TICK: Duration = Duration::from_millis(100);
/// The longest a move should take, in milliseconds.
const SLOW: f64 = 100.0;
/// More virtual time than any wait between two moves of the player.
const REPLAY_TICKS: usize = 10 * 60 * 10;

/// Everything needed to repeat the current match. The cards depend only on the seed.
/// The moves of the bots are kept because thinking them up again takes seconds.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct Log {
    seed: u64,
    commands: Vec<Value>,
    bots: Vec<Move>,
}

#[derive(Debug)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub struct Solo {
    table: Table,
    now: Duration,
    log: Log,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
impl Solo {
    #[cfg_attr(
        target_arch = "wasm32",
        wasm_bindgen::prelude::wasm_bindgen(constructor)
    )]
    pub fn new(seed: u64) -> Self {
        Self {
            table: Table::new(Duration::ZERO, fastrand::Rng::with_seed(seed)),
            now: Duration::ZERO,
            log: Log {
                seed,
                ..Log::default()
            },
        }
    }

    /// Repeats a saved match. Returns nothing if it does not fit this version of the game.
    pub fn restore(saved: &str) -> Option<Self> {
        let log: Log = serde_json::from_str(saved).ok()?;
        let mut solo = Self::new(log.seed);
        solo.table.known_moves = log.bots.into();
        for command in log.commands {
            let mut waits = 0;
            while !solo.apply(&command) {
                waits += 1;
                if waits > REPLAY_TICKS {
                    return None;
                }
                solo.tick();
            }
        }
        Some(solo)
    }

    /// The match so far, for `restore`.
    pub fn save(&self) -> String {
        let log = Log {
            bots: self.table.bot_moves.clone(),
            ..self.log.clone()
        };
        json!(log).to_string()
    }

    /// Applies one JSON command of the page. Returns whether the rules allow it.
    pub fn command(&mut self, command: &str) -> bool {
        serde_json::from_str(command).is_ok_and(|command| self.apply(&command))
    }

    /// Lets 100 ms pass. Returns whether anything visible changed.
    pub fn tick(&mut self) -> bool {
        self.now += TICK;
        self.table.tick(self.now)
    }

    /// Tells how many milliseconds the last tick took. On a slow phone the bots
    /// then think less, so that no move takes much longer than a tenth of a second.
    pub fn pace(&mut self, spent: f64) {
        let effort = self.table.effort as f64;
        let wish = if spent > SLOW {
            effort * 0.8 * SLOW / spent
        } else if spent > 0.2 * SLOW && spent < 0.5 * SLOW {
            effort + 1.0
        } else {
            return;
        };
        self.table.effort = (wish as usize).clamp(1, crate::bot::BEST.effort);
    }

    /// The same state message that a server sends.
    pub fn view(&self) -> String {
        self.table.view(PLAYER).to_string()
    }
}

impl Solo {
    fn apply(&mut self, json: &Value) -> bool {
        let Ok(command) = Command::deserialize(json) else {
            return false;
        };
        // A repeated match has no use for the pause after a round.
        let keep = !matches!(command, Command::Ready);
        let done = self.table.command(PLAYER, 1, command, self.now).is_ok();
        if done && json["type"] == "start" && self.log.commands.iter().any(|c| c["type"] == "start")
        {
            self.forget_old_match();
        } else if done && keep {
            self.log.commands.push(json.clone());
        }
        done
    }

    /// Begins the log again with the new match, so that it does not grow for ever.
    fn forget_old_match(&mut self) {
        let sit = self.log.commands.iter().rfind(|c| c["type"] == "sit");
        let commands = [sit.cloned(), Some(json!({"type": "start"}))];
        let effort = self.table.effort;
        *self = Self::new(self.log.seed.wrapping_add(1));
        self.table.effort = effort;
        for command in commands.iter().flatten() {
            self.apply(command);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bots_think_less_on_a_slow_phone_and_recover() {
        let mut solo = Solo::new(1);
        let full = solo.table.effort;
        solo.pace(400.0);
        let less = solo.table.effort;
        assert!(less > 0 && less <= full / 4, "{less} of {full}");
        solo.pace(1.0);
        assert_eq!(solo.table.effort, less);
        for _ in 0..1000 {
            solo.pace(30.0);
        }
        assert_eq!(solo.table.effort, full);
        solo.pace(1e9);
        assert_eq!(solo.table.effort, 1);
    }

    fn state(solo: &Solo) -> Value {
        serde_json::from_str(&solo.view()).expect("state")
    }

    /// Plays until the match has reached this round and the player is to move.
    fn play_to_round(solo: &mut Solo, round: u64) {
        for _ in 0..200_000 {
            let game = state(solo)["game"].clone();
            let mine = game["turn"] == 0;
            if game["phase"] == "game_over" || (game["round"] == round && mine) {
                return;
            }
            let command = match game["phase"].as_str() {
                Some("bidding") if mine => {
                    let bid = u64::from(game["forbidden_bid"] == 0);
                    json!({"type": "bid", "bid": bid})
                }
                Some("playing") if mine => json!({"type": "play", "card": game["legal"][0]}),
                Some("round_end") => json!({"type": "ready"}),
                _ => {
                    solo.tick();
                    continue;
                }
            };
            assert!(solo.command(&command.to_string()), "{command}");
            solo.tick();
        }
        panic!("the match is stuck");
    }

    fn started() -> Solo {
        let mut solo = Solo::new(9);
        assert!(solo.command(r#"{"type":"sit","name":"Ada"}"#));
        assert!(solo.command(r#"{"type":"start"}"#));
        solo
    }

    #[test]
    fn a_reloaded_page_continues_the_same_match() {
        let mut solo = started();
        play_to_round(&mut solo, 3);
        let mut again = Solo::restore(&solo.save()).expect("same version");
        // The replay stops right after the last move, before the bots answer.
        for _ in 0..1000 {
            if state(&again) == state(&solo) {
                return;
            }
            again.tick();
        }
        panic!("the restored match differs");
    }

    #[test]
    fn a_save_that_does_not_fit_is_refused() {
        let mut solo = started();
        play_to_round(&mut solo, 1);
        let mut log = solo.log.clone();
        log.seed += 1;
        assert!(Solo::restore(&json!(log).to_string()).is_none());
        assert!(Solo::restore("{}").is_none());
        // A save from before the bots' moves were kept.
        let old = json!({"seed": 9, "commands": []}).to_string();
        assert!(Solo::restore(&old).is_none());
    }

    #[test]
    fn a_finished_match_can_be_followed_by_another() {
        let mut solo = started();
        play_to_round(&mut solo, 99);
        assert_eq!(state(&solo)["game"]["phase"], "game_over");
        assert!(solo.command(r#"{"type":"start"}"#));
        assert_eq!(state(&solo)["game"]["round"], 0);
        assert_eq!(state(&solo)["seats"][0]["name"], "Ada");
        assert_eq!(solo.log.commands.len(), 2);
    }
}
