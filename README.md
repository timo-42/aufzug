# Aufzug

A trick-taking card game with 19 rounds, for you and three bots. **[Play it in the browser](https://timo-42.github.io/aufzug/)**, on a computer or a phone, in German or English.

Everything runs in your browser. The page sends nothing anywhere and keeps your name, language and current match in the browser's own storage.

The rules and the bots are written in Rust. Their source and how the bots learned is in [engine](engine/README.md), under the [GPL 3](engine/LICENSE). `table.js` and `table_bg.wasm` are built from it. `table_bg.wasm` also contains the Rust standard library and the open-source crates in [LICENSES.txt](LICENSES.txt).
