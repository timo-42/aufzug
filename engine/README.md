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
2. **Expert iteration** (`src/net.rs`, `lab collect` and `lab train`). The bot with search notes how good it found every choice. Networks learn to see that at a glance. The search then thinks with the new networks and becomes the next teacher. The bot learns at tables with a crowd of others: itself, careless copies, bots from several stages of the evolution and the old bot by hand. That keeps it from relying on everybody playing like itself.
3. **Search while playing** (`src/bot.rs`). The bot imagines many deals of the cards it cannot see. Deals that explain what the others announced and played come more often. Every choice is played to the end of the round, with others who are a little unpredictable, and clearly worse choices are dropped early. It never looks at hidden cards.

`src/champion` holds the networks in the game. `fast` plays the imagined rounds. `judge` values the cards and `bidder` the announcements once for each real decision. They see more, and their first instinct counts next to the search. `generations` keeps some brains from the evolution: the number is the generation.

## The laboratory

```sh
cargo build --release --bin lab
cd src/champion
lab=../../target/release/lab; g=../../generations
$lab evolve runs/1 1500
$lab collect fast.net/judge.net/bidder.net new.les 6000 10 1 $g/00050.brain $g/00100.brain $g/01500.brain
$lab train judge judge.net new-judge.net 40 0.002 exam.les new.les
$lab arena 1000 old fast.net/judge.net/bidder.net fast.net/judge.net/bidder.net,effort=0
$lab arena 1000 $g/01500.brain,effort=0+old+fast.net fast.net/judge.net/bidder.net
```

`evolve` takes about 10 minutes on 20 threads. `collect` writes down about 1.6 million decisions in 7 minutes, and `train` compares the network with the search on `exam.les`, another collected file. `pack` writes three networks at half the size, as they are in `src/champion`. `arena` lets one bot play whole matches against three rivals, with the same cards in every seat. `old` is the bot from before the evolution. The settings after a file name are the fields of `Skill` in `src/bot.rs`.
