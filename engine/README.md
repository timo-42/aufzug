# Engine

The table, the rules and the bots of Aufzug in Rust. The page runs them as WebAssembly. The rules and the table come from the `open-games` repository, which also has the server for several people.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
python3 build.py      # writes table.js, table_bg.wasm and LICENSES.txt one folder up
cargo test --release
```

## The bot

Nobody told the bot any strategy. It learned in two steps, and thinks ahead when it plays.

1. **Evolution** (`src/brain.rs`, `lab evolve`). A small neural network began with random numbers. In every generation 200 mutants of the champion play the same cards, and the champion moves towards those that scored more than their rivals.
2. **Expert iteration** (`src/net.rs`, `lab school`). The bot with search plays against itself and notes how good it found every choice. A larger network learns to see that at a glance. The search then thinks with the new network and becomes the next teacher. The first teacher was the winner of the evolution.
3. **Search while playing** (`src/bot.rs`). The bot imagines many deals of the cards it cannot see. Deals that explain what the others announced and played come more often. The network plays every choice to the end of the round, and the bot takes the best one. It never looks at hidden cards.

`src/champion.net` is the network in the game. `generations` keeps some brains from the evolution: the number is the generation.

## The laboratory

```sh
cargo run --release --bin lab -- evolve runs/1 1500
cargo run --release --bin lab -- school runs/2 generations/01500.brain 6 800 20
cargo run --release --bin lab -- arena 400 old src/champion.net src/champion.net,samples=0
```

`evolve` takes about 10 minutes on 20 threads and `school` about an hour. `arena` lets one bot play whole matches against three equal rivals, with the same cards in every seat. `old` is the bot from before the evolution. The settings after a file name are the fields of `Skill` in `src/bot.rs`.
