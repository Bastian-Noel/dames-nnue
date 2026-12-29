mod arena;
mod protocol;

use draughts10::{Engine, Limits, Network, Options, board::Position, perft::perft};
use std::error::Error;
use std::sync::Arc;

const USAGE: &str = "\
usage: draughts10 [COMMAND]
  (none)                 play: reads commands like those of UCI from standard input
  perft [DEPTH] [FEN]    count positions, a test of the move generator
  bench [DEPTH] [NET]    a fixed workload, to measure speed
  arena ...              matches between engines";

fn perft_command(args: &[String]) -> Result<(), Box<dyn Error>> {
    let depth: u32 = args.first().and_then(|a| a.parse().ok()).unwrap_or(9);
    let position: Position = args.get(1).map_or(Ok(Position::START), |fen| fen.parse())?;
    for d in 1..=depth {
        let t = std::time::Instant::now();
        let n = perft(&position, d);
        let s = t.elapsed().as_secs_f64();
        println!("{d:2} {n:14} {s:8.3}s {:8.1} Mn/s", n as f64 / s / 1e6);
    }
    Ok(())
}

/// Positions of a game played by random moves, always the same.
fn bench(args: &[String]) -> Result<(), Box<dyn Error>> {
    let depth: u32 = args.first().and_then(|a| a.parse().ok()).unwrap_or(13);
    let network = args.get(1).map(Network::load).transpose()?.map(Arc::new);
    let mut engine = Engine::new(&Options { hash_kb: 16 << 10, network, ..Default::default() })?;
    let (mut nodes, mut seconds, mut seed) = (0, 0.0, 5u64);
    for plies in [0, 6, 10, 14, 20, 26, 32, 40, 48, 56, 64, 72] {
        let mut p = Position::START;
        for _ in 0..plies {
            let moves = p.legal_moves();
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            if !moves.is_empty() {
                p = p.make(moves[(seed >> 33) as usize % moves.len()]);
            }
        }
        engine.new_game();
        engine.set_position(p, &[]);
        let info = engine.go(&Limits::depth(depth), |_| {});
        let best = info.best().map_or("-".into(), |m| m.to_string());
        println!("{:>10} nodes  score {:>5}  {best:<6} {p}", info.nodes, info.score);
        nodes += info.nodes;
        seconds += info.time.as_secs_f64();
    }
    println!("{nodes} nodes {seconds:.3} s {:.0} nodes/s", nodes as f64 / seconds);
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or_default();
    let result = match args.first().map(String::as_str) {
        None => protocol::run(),
        Some("perft") => perft_command(rest),
        Some("bench") => bench(rest),
        Some("arena") => arena::run(rest),
        _ => Err(USAGE.into()),
    };
    if let Err(message) = result {
        eprintln!("{message}");
        std::process::exit(1);
    }
}
