//! The laboratory: evolves the bots and measures them. Not part of the game.
mod arena;
mod evolve;
mod old_bot;
mod school;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("evolve") => evolve::run(&args[1..]),
        Some("school") => school::run(&args[1..]),
        Some("arena") => arena::run(&args[1..]),
        _ => eprintln!("usage: lab evolve <folder> <generations> | lab arena <matches> <a> <b> …"),
    }
}
