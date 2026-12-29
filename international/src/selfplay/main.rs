//! `selfplay10`: training positions from games of the engine with itself, that
//! of `lab/selfplay` for the board of 100 squares.
//!
//! A game opens with random moves, or with a random placement so that kings and
//! thin positions are represented. Written are the positions without a capture
//! for the side to move, with the score of the search and the result of the
//! game, and with `--visited` some that the searches evaluated on the way, with
//! the score of a search of their own and no result.

use draughts10::bitboard::{BOARD, FIRST_RANK, LAST_RANK};
use draughts10::board::{Board, Color, Position, White};
use draughts10::engine::{Engine, Limits, Options};
use draughts10::eval::nnue::Network;
use draughts10::movegen::has_capture;
use draughts10::score::is_decisive;
use std::error::Error;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const USAGE: &str = "\
usage: selfplay10 generate --out FILE [options]
  --positions N      stop after about N positions, default 1000000
  --nodes N          search nodes per move, default 5000
  --threads T        default 1
  --network FILE     network to play with, default the hand-written evaluation
  --seed N           different seeds give different games, default 1
  --visited N        positions from each search, besides that of the game, default 0
  --visited-nodes N  search nodes for each of them, default 2000
  --plies A-B        random moves of an opening, default 10-16
  --level N          an opening is played if a search scores it below N, default 400
FILE appears when it is complete.
       selfplay10 moves COUNT SEED
prints positions of random games and their legal moves, to compare generators.";

/// Share of games, in 1/16, that start from a random placement.
const PLACEMENT_SHARE: u64 = 2;
/// Scores beyond this all mean "won" to the trainer.
const SCORE_CAP: i32 = 3000;

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (self.0 ^ self.0 >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ z >> 31
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// One training position, 28 bytes in the file: `lab/harness.py`
/// reads the same layout.
#[derive(Clone, Copy)]
struct Sample {
    /// Turned so that the side to move is White.
    board: Board,
    score: i16,
    /// 1, 0 or -1 for the side to move.
    result: i8,
    visited: bool,
}

impl Sample {
    fn new(board: Board, score: i32, visited: bool) -> Sample {
        Sample { board, score: score.clamp(-SCORE_CAP, SCORE_CAP) as i16, result: 0, visited }
    }

    fn write(&self, out: &mut Vec<u8>) {
        for word in [self.board.white, self.board.black, self.board.kings] {
            out.extend(word.to_le_bytes());
        }
        out.extend(self.score.to_le_bytes());
        out.extend([self.result as u8, self.visited as u8]);
    }
}

#[derive(Clone)]
struct Rules {
    nodes: u64,
    visited: usize,
    visited_nodes: u64,
    plies: (u64, u64),
    level: i32,
}

struct Player {
    rules: Rules,
    engine: Engine,
    /// Searches the positions visited by `engine`.
    judge: Engine,
}

fn own_view(p: &Position) -> Board {
    if p.side == Color::White { p.board } else { p.board.flipped() }
}

impl Player {
    fn new(rules: &Rules, options: &Options) -> Result<Player, std::collections::TryReserveError> {
        let sized = |nodes: u64| Options { hash_kb: (nodes / 40).clamp(128, 4096) as usize, ..options.clone() };
        Ok(Player { rules: rules.clone(), engine: Engine::new(&sized(rules.nodes))?, judge: Engine::new(&sized(rules.visited_nodes))? })
    }

    /// Some of the positions evaluated since the last call, with scores.
    fn visited(&mut self, random: &mut Random, samples: &mut Vec<Sample>) {
        let Rules { nodes, visited, visited_nodes, .. } = self.rules;
        if visited == 0 {
            return;
        }
        // About four times as many as needed, to choose from.
        let mut boards = self.engine.visited((nodes / (4 * visited as u64)) as u32 | 1);
        for _ in 0..visited.min(boards.len()) {
            let board = boards.swap_remove(random.below(boards.len() as u64) as usize);
            self.judge.set_position(Position::new(board, Color::White), &[]);
            let info = self.judge.go(&Limits::nodes(visited_nodes), |_| {});
            if info.depth > 0 {
                samples.push(Sample::new(board, info.score, true));
            }
        }
    }

    /// A starting position that is neither finished nor decided.
    fn opening(&mut self, random: &mut Random) -> Position {
        loop {
            let p = if random.below(16) < PLACEMENT_SHARE { placement(random) } else { random_moves(self.rules.plies, random) };
            if p.legal_moves().is_empty() {
                continue;
            }
            self.engine.set_position(p, &[]);
            if self.engine.go(&Limits::nodes(2000), |_| {}).score.abs() < self.rules.level {
                return p;
            }
        }
    }

    fn play(&mut self, random: &mut Random) -> Vec<Sample> {
        let start = self.opening(random);
        // Those of the opening are not used.
        self.engine.visited(u32::MAX);
        self.engine.new_game();
        let stop = Arc::new(AtomicBool::new(false));
        let limits = Limits { stop: Some(stop.clone()), ..Limits::nodes(self.rules.nodes) };
        let (mut p, mut moves, mut history) = (start, Vec::new(), vec![start]);
        let (mut samples, mut visited) = (Vec::<(Color, Sample)>::new(), Vec::new());
        let white_result = loop {
            let legal = p.legal_moves();
            if legal.is_empty() {
                break if p.side == Color::White { -1 } else { 1 };
            }
            if draughts10::game::draw(&history).is_some() {
                break 0;
            }
            let view = own_view(&p);
            let capturing = has_capture::<White>(&view);
            let best = if capturing && legal.len() == 1 {
                legal[0]
            } else {
                stop.store(false, Relaxed);
                self.engine.set_position(start, &moves);
                // A proven result does not change with more depth.
                let info = self.engine.go(&limits, |info| stop.store(is_decisive(info.score), Relaxed));
                if !capturing && info.depth > 0 {
                    samples.push((p.side, Sample::new(view, info.score, false)));
                }
                if info.depth > 0 && !is_decisive(info.score) {
                    self.visited(random, &mut visited);
                }
                info.best().expect("there are legal moves")
            };
            moves.push(best);
            p = p.make(best);
            history.push(p);
        };
        let of = |side| if side == Color::White { white_result } else { -white_result };
        samples.into_iter().map(|(side, s)| Sample { result: of(side), ..s }).chain(visited).collect()
    }
}

fn random_moves((fewest, most): (u64, u64), random: &mut Random) -> Position {
    let mut p = Position::START;
    for _ in 0..fewest + random.below(most - fewest + 1) {
        let moves = p.legal_moves();
        if moves.is_empty() {
            break;
        }
        p = p.make(moves[random.below(moves.len() as u64) as usize]);
    }
    p
}

/// Equal or nearly equal numbers of pieces on random squares, some crowned.
fn placement(random: &mut Random) -> Position {
    let mut b = Board::EMPTY;
    let men = 3 + random.below(9) as u32;
    let kings = random.below(5);
    for is_white in [true, false] {
        let count = men + random.below(4).saturating_sub(2) as u32;
        let promotion = if is_white { LAST_RANK } else { FIRST_RANK };
        let mut placed = 0;
        while placed < count {
            let bit = 1u64 << random.below(54);
            if bit & BOARD & !b.occupied() == 0 {
                continue;
            }
            if random.below(16) < kings {
                b.kings |= bit;
            } else if bit & promotion != 0 {
                continue;
            }
            if is_white { b.white |= bit } else { b.black |= bit }
            placed += 1;
        }
    }
    Position::new(b, if random.below(2) == 0 { Color::White } else { Color::Black })
}

fn generate(args: &[String]) -> Result<(), Box<dyn Error>> {
    let (mut out, mut positions, mut threads, mut seed) = (None, 1_000_000u64, 1usize, 1u64);
    let mut rules = Rules { nodes: 5000, visited: 0, visited_nodes: 2000, plies: (10, 16), level: 400 };
    let mut options = Options::default();
    for pair in args.chunks(2) {
        let [flag, value] = pair else { return Err(USAGE.into()) };
        let number = || value.parse::<u64>().map_err(|_| format!("bad value for {flag}: {value}"));
        match flag.as_str() {
            "--out" => out = Some(value.clone()),
            "--positions" => positions = number()?,
            "--nodes" => rules.nodes = number()?,
            "--threads" => threads = number()?.max(1) as usize,
            "--seed" => seed = number()?,
            "--visited" => rules.visited = number()? as usize,
            "--visited-nodes" => rules.visited_nodes = number()?,
            "--level" => rules.level = number()?.clamp(1, 8000) as i32,
            "--network" => options.network = Some(Arc::new(Network::load(value)?)),
            "--plies" => {
                let (a, b) = value.split_once('-').ok_or("need A-B")?;
                rules.plies = (a.parse()?, b.parse()?);
                if rules.plies.0 > rules.plies.1 {
                    return Err("need A-B, A not above B".into());
                }
            }
            _ => return Err(format!("unknown option: {flag}\n{USAGE}").into()),
        }
    }
    let out = out.ok_or(USAGE)?;
    let partial = format!("{out}.part");
    let file = Mutex::new(std::fs::File::create(&partial)?);
    let players = (0..threads).map(|_| Player::new(&rules, &options)).collect::<Result<Vec<_>, _>>()?;
    let (written, games) = (AtomicU64::new(0), AtomicU64::new(0));
    let start = Instant::now();
    std::thread::scope(|scope| {
        for (i, mut player) in players.into_iter().enumerate() {
            let (file, written, games) = (&file, &written, &games);
            let mut random = Random(Random(seed ^ Random(i as u64).next()).next());
            scope.spawn(move || {
                let mut bytes = Vec::new();
                while written.load(Relaxed) < positions {
                    let samples = player.play(&mut random);
                    bytes.clear();
                    samples.iter().for_each(|s| s.write(&mut bytes));
                    // One write per game keeps the samples of a game together.
                    file.lock().expect("writers do not panic").write_all(&bytes).expect("the disk has room");
                    let n = written.fetch_add(samples.len() as u64, Relaxed) + samples.len() as u64;
                    let g = games.fetch_add(1, Relaxed) + 1;
                    if g.is_multiple_of(2_000) {
                        println!("{g} games, {n} positions, {:.0}/s", n as f64 / start.elapsed().as_secs_f64());
                    }
                }
            });
        }
    });
    std::fs::rename(&partial, &out)?;
    let (games, positions) = (games.into_inner(), written.into_inner());
    println!("{games} games, {positions} positions, {:.0}/s", positions as f64 / start.elapsed().as_secs_f64());
    Ok(())
}

/// Lines `side white black kings : moves`, the moves sorted as text.
fn moves(args: &[String]) -> Result<(), Box<dyn Error>> {
    let [count, seed] = args else { return Err(USAGE.into()) };
    let (count, mut random) = (count.parse::<usize>()?, Random(seed.parse()?));
    let mut text = String::new();
    let mut done = 0;
    while done < count {
        let mut p = if random.below(2) == 0 { placement(&mut random) } else { Position::START };
        for _ in 0..120 {
            let moves = p.legal_moves();
            let mut names: Vec<String> = moves.iter().map(|m| m.exact()).collect();
            names.sort();
            let side = if p.side == Color::White { 'W' } else { 'B' };
            text += &format!("{side} {} {} {} : {}\n", p.board.white, p.board.black, p.board.kings, names.join(" "));
            done += 1;
            if moves.is_empty() || done == count {
                break;
            }
            p = p.make(moves[random.below(moves.len() as u64) as usize]);
        }
    }
    std::io::stdout().write_all(text.as_bytes())?;
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("generate") => generate(&args[1..]),
        Some("moves") => moves(&args[1..]),
        _ => Err(USAGE.into()),
    };
    if let Err(message) = result {
        eprintln!("{message}");
        std::process::exit(1);
    }
}
