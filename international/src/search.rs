//! Principal variation search, that of `shashki` without its endgame parts.
//!
//! * Captures are mandatory, so a position with captures is never evaluated:
//!   below depth 0 all captures are searched until the position is quiet.
//! * A single legal move costs no depth.
//! * There is no null move: zugzwang is everywhere. ProbCut replaces it.

use crate::board::{Black, Board, Color, DRAW_PLIES, Position, Side, White};
use crate::eval::Evaluator;
use crate::hash::hash;
use crate::movegen::{captures, generate, has_capture, has_move, has_quiet, quiets};
use crate::moves::{MAX_MOVES, Move, MoveList};
use crate::params::Params;
use crate::score::{DRAW, EVAL_LIMIT, INFINITE, MAX_PLY, WIN, is_decisive};
use crate::tt::{Bound, Entry, NO_MOVE, Table};
use core::hint::select_unpredictable;
use core::mem::MaybeUninit;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Instant;

/// How many nodes pass between two looks at the clock and the stop flag.
const CHECK_INTERVAL: u64 = 1024;
const STOP_INTERVAL: u64 = 1024;
/// How many boards before the root are kept, for repetitions.
const GAME_TAIL: usize = 64;
const _: () = assert!(GAME_TAIL > DRAW_PLIES as usize);

/// What all threads of one search have in common.
pub struct Shared<'a> {
    pub table: &'a Table,
    /// Set from outside to end the search.
    pub cancel: Option<&'a AtomicBool>,
    /// Set by the main thread when the search is over.
    pub stop: AtomicBool,
    /// Nodes of finished check intervals, over all threads.
    pub nodes: OwnLine<AtomicU64>,
}

/// Alone on its cache line (two, as they are fetched in pairs).
#[repr(align(128))]
pub struct OwnLine<T>(pub T);

/// State of one thread that is worth keeping from move to move.
pub struct Memory<E> {
    eval: E,
    history: Box<History>,
    killers: [[Move; 2]; MAX_PLY],
    path: Box<[Board; GAME_TAIL + MAX_PLY + 1]>,
    pv: Box<[Line; MAX_PLY + 1]>,
    /// Plies, in 1024ths, by depth and number of moves already searched.
    reductions: Box<[[i16; 64]; 64]>,
    params: Params,
}

#[derive(Clone, Copy)]
struct Line {
    len: usize,
    moves: [Move; MAX_PLY],
}

impl<E> Memory<E> {
    #[cfg(feature = "visited")]
    pub fn evaluator(&mut self) -> &mut E {
        &mut self.eval
    }

    pub fn new(eval: E, params: Params) -> Memory<E> {
        let mut reductions = Box::new([[0; 64]; 64]);
        for (depth, row) in reductions.iter_mut().enumerate().skip(1) {
            for (index, r) in row.iter_mut().enumerate().skip(1) {
                let growth = (depth as f64).ln() * (index as f64).ln();
                *r = (params.lmr_base as f64 + params.lmr_slope as f64 * growth) as i16;
            }
        }
        Memory {
            eval,
            history: Box::new(History::new()),
            killers: [[Move::NONE; 2]; MAX_PLY],
            path: Box::new([Board::EMPTY; GAME_TAIL + MAX_PLY + 1]),
            pv: Box::new([Line { len: 0, moves: [Move::NONE; MAX_PLY] }; MAX_PLY + 1]),
            reductions,
            params,
        }
    }

    pub fn forget(&mut self) {
        *self.history = History::new();
    }
}

/// How often quiet moves were good, by side, origin and destination.
struct History {
    butterfly: [[i16; 4096]; 2],
}

const HISTORY_LIMIT: i32 = 8192;

impl History {
    const fn new() -> History {
        History { butterfly: [[0; 4096]; 2] }
    }

    #[inline(always)]
    fn get<S: Side>(&self, m: Move) -> i32 {
        self.butterfly[S::COLOR as usize][m.from_to()] as i32
    }

    /// Moves a value towards ±limit by `bonus`, more slowly the closer it is.
    #[inline(always)]
    fn update<S: Side>(&mut self, m: Move, bonus: i32) {
        let h = &mut self.butterfly[S::COLOR as usize][m.from_to()];
        *h += (bonus - *h as i32 * bonus.abs() / HISTORY_LIMIT) as i16;
    }
}

/// Limits in the form the search checks them.
#[derive(Clone, Copy)]
pub struct Budget {
    pub depth: u32,
    pub nodes: u64,
    /// No new iteration is started after this.
    pub soft: Option<Instant>,
    /// The search is abandoned at this point.
    pub hard: Option<Instant>,
}

#[derive(Clone)]
pub struct RootMove {
    pub mv: Move,
    pub score: i32,
    pub pv: Vec<Move>,
}

/// What one thread has to do, see `search`.
pub struct Task<'a> {
    pub root: &'a Position,
    /// The boards before it, oldest first.
    pub game: &'a [Board],
    /// The moves to choose from, at least one.
    pub moves: Vec<Move>,
    pub first_depth: u32,
    pub budget: Budget,
    /// Whether this thread owns the clock and the node limit.
    pub main: bool,
}

/// State of a finished iteration.
pub struct Iteration<'a> {
    pub depth: u32,
    pub nodes: u64,
    pub best: &'a RootMove,
}

/// Both clocks of the draw rules in one number: the low half counts the plies
/// without a capture or a move by a man, the high half those of an ending
/// against a lone king.
#[derive(Clone, Copy)]
struct Clock(u32);

impl Clock {
    /// After captures: the draw rules begin anew.
    const FRESH: Clock = Clock(0);

    #[inline(always)]
    fn of(p: &Position) -> Clock {
        // A draw is a draw, however far the counter of a given position is.
        Clock(p.quiet_plies.min(DRAW_PLIES) | p.ending_plies.min(DRAW_PLIES) << 16)
    }

    #[inline(always)]
    fn quiet(self) -> u32 {
        self.0 & 0xFFFF
    }

    #[inline(always)]
    fn ending(self) -> u32 {
        self.0 >> 16
    }

    /// The clock after a move that leads to the board `b`.
    #[inline(always)]
    fn after(self, m: Move, b: &Board) -> Clock {
        let quiet = if m.is_irreversible() { 0 } else { self.quiet() + 1 };
        if b.piece_count() > 4 {
            return Clock(quiet);
        }
        let calm = !m.is_capture() && !m.is_promotion() && b.ending() != 0;
        Clock(quiet | if calm { self.ending() + 1 } else { 0 } << 16)
    }

    /// Table key of a node whose position has the hash `h`. Positions close to a
    /// draw limit are kept apart from the same position with a fresh counter;
    /// early on the counter is ignored.
    #[inline(always)]
    fn key(self, h: u64) -> u64 {
        if self.0 < 34 {
            return h;
        }
        let quiet = if self.quiet() < 34 { 0 } else { self.quiet() / 4 };
        h ^ ((quiet | self.ending() / 2 << 8) as u64).wrapping_mul(0x9E6C_63D0_876A_3F6B)
    }
}

/// Whether children are made one move ahead of their turn. It only helps where
/// `prefetch` does something.
const AHEAD: bool = cfg!(target_arch = "x86_64");

/// Up to this depth the estimate alone can end a search.
const SHALLOW: i32 = 3;

struct Searcher<'a, E> {
    shared: &'a Shared<'a>,
    /// That of `shared`.
    table: &'a Table,
    memory: &'a mut Memory<E>,
    budget: Budget,
    /// The thread that owns the clock and the node limit.
    main: bool,
    nodes: u64,
    flushed: u64,
    next_check: u64,
    stopped: bool,
}

impl<'a, E: Evaluator> Searcher<'a, E> {
    fn new(shared: &'a Shared<'a>, memory: &'a mut Memory<E>, budget: Budget, main: bool) -> Self {
        let next_check = if main { CHECK_INTERVAL.min(budget.nodes) } else { STOP_INTERVAL };
        memory.killers = [[Move::NONE; 2]; MAX_PLY];
        Searcher { shared, table: shared.table, memory, budget, main, nodes: 0, flushed: 0, next_check, stopped: false }
    }

    /// Iterative deepening from `root`. `game` holds the boards before it,
    /// oldest first. Returns the moves, best first; `moves` must not be empty.
    fn run(
        &mut self,
        root: &Position,
        game: &[Board],
        moves: Vec<Move>,
        first_depth: u32,
        mut report: impl FnMut(Iteration),
    ) -> Vec<RootMove> {
        let tail = &game[game.len().saturating_sub(GAME_TAIL)..];
        // Boards of an earlier search must not look like repetitions.
        self.memory.path[..GAME_TAIL - tail.len()].fill(Board::EMPTY);
        self.memory.path[GAME_TAIL - tail.len()..GAME_TAIL].copy_from_slice(tail);
        self.memory.path[GAME_TAIL] = root.board;

        let mut list: Vec<RootMove> = moves.into_iter().map(|mv| RootMove { mv, score: -INFINITE, pv: vec![mv] }).collect();
        let mut score = 0;
        for depth in first_depth..=self.budget.depth.min(MAX_PLY as u32 - 1) {
            score = match root.side {
                Color::White => self.aspire::<White>(root, &mut list, depth as i32, score),
                Color::Black => self.aspire::<Black>(root, &mut list, depth as i32, score),
            };
            if self.stopped {
                break;
            }
            let nodes = self.shared.nodes.0.load(Relaxed) + self.nodes - self.flushed;
            report(Iteration { depth, nodes, best: &list[0] });
            if self.main && self.budget.soft.is_some_and(|t| list.len() == 1 || Instant::now() >= t) {
                break;
            }
        }
        self.flush();
        list
    }

    /// One iteration with a window around the previous score.
    fn aspire<S: Side>(&mut self, root: &Position, list: &mut [RootMove], depth: i32, previous: i32) -> i32 {
        let width = self.memory.params.aspiration;
        let mut width = if depth >= 5 && !is_decisive(previous) { width } else { INFINITE };
        let mut alpha = (previous - width).max(-INFINITE);
        let mut beta = (previous + width).min(INFINITE);
        loop {
            let score = self.root::<S>(root, list, depth, alpha, beta);
            if self.stopped || (alpha < score && score < beta) {
                return score;
            }
            width *= 4;
            if width > 400 {
                width = INFINITE;
            }
            if score <= alpha {
                alpha = (score - width).max(-INFINITE);
            } else {
                beta = (score + width).min(INFINITE);
            }
        }
    }

    /// Searches the root moves in order and keeps the best in front.
    fn root<S: Side>(&mut self, root: &Position, list: &mut [RootMove], depth: i32, mut alpha: i32, beta: i32) -> i32 {
        let mut best = -INFINITE;
        if self.count_node() {
            return best;
        }
        let new_depth = if list.len() == 1 { depth } else { depth - 1 };
        let clock = Clock::of(root);
        for i in 0..list.len() {
            let m = list[i].mv;
            let child = root.board.make::<S>(m);
            let clock = clock.after(m, &child);
            let key = clock.key(hash::<S::Opp>(&child));
            let mut score = -INFINITE;
            if i > 0 {
                score = -self.search::<S::Opp, false>(&child, key, clock, new_depth, 1, -alpha - 1, -alpha, NO_MOVE);
            }
            if i == 0 || score > alpha {
                score = -self.search::<S::Opp, true>(&child, key, clock, new_depth, 1, -beta, -alpha, NO_MOVE);
            }
            if self.stopped {
                return best;
            }
            list[i].score = if i == 0 || score > alpha { score } else { -INFINITE };
            if score > best {
                best = score;
                if i == 0 || score > alpha {
                    let line = &self.memory.pv[1];
                    list[i].pv.truncate(1);
                    list[i].pv.extend_from_slice(&line.moves[..line.len]);
                    // Moves that were best before stay right behind this one.
                    list[..=i].rotate_right(1);
                }
                alpha = alpha.max(score);
                if alpha >= beta {
                    break;
                }
            }
        }
        best
    }

    /// Score of `b` for the side to move `S`, searched `depth` plies deep.
    ///
    /// `key` is the table key of this node, only used for a positive depth.
    /// The move with the index `excluded` is left out; there must be others.
    /// Fail-soft: the result may lie outside the window.
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    fn search<S: Side, const PV: bool>(
        &mut self,
        b: &Board,
        key: u64,
        clock: Clock,
        depth: i32,
        ply: usize,
        alpha: i32,
        beta: i32,
        excluded: usize,
    ) -> i32 {
        if PV {
            self.memory.pv[ply].len = 0;
        }
        if depth <= 0 {
            self.quiesce::<S>(b, clock, ply, alpha, beta)
        } else {
            self.node::<S, PV>(b, key, clock, depth, ply, alpha, beta, excluded)
        }
    }

    /// `search` for a positive depth.
    #[allow(clippy::too_many_arguments)]
    fn node<S: Side, const PV: bool>(
        &mut self,
        b: &Board,
        key: u64,
        clock: Clock,
        mut depth: i32,
        ply: usize,
        mut alpha: i32,
        mut beta: i32,
        excluded: usize,
    ) -> i32 {
        if self.count_node() {
            return 0;
        }
        let seen = self.seen(b, clock, ply);
        if let Some(score) = self.known::<S>(b, clock, ply, seen) {
            return score;
        }

        // Nothing better than winning right away, nothing worse than having
        // lost already.
        alpha = alpha.max(ply as i32 - WIN);
        beta = beta.min(WIN - ply as i32 - 1);

        // The score that a table entry lets the node return at once.
        let cut_off = |found: Option<Entry>| {
            let e = found?;
            let cut = match e.bound {
                Bound::Exact => true,
                Bound::Lower => e.score >= beta,
                Bound::Upper => e.score <= alpha,
            };
            if PV || !cut || e.depth < depth || alpha >= beta || ply >= MAX_PLY - 1 || excluded != NO_MOVE {
                return None;
            }
            Some(if seen > 0 { DRAW } else { e.score })
        };

        // The table comes first, as a cut-off here needs no moves: only
        // positions that have some get into it.
        let found = self.table.probe(key, ply);
        if let Some(score) = cut_off(found) {
            return score;
        }
        let mut list = MoveList::new();
        let capturing = captures::<S>(b, &mut list);
        let table_move = found.map_or(NO_MOVE, |e| e.best);
        if !capturing && !has_quiet::<S>(b) {
            return ply as i32 - WIN;
        }
        if let Some(score) = self.settled::<S>(b, capturing, seen, ply) {
            return score;
        }
        if alpha >= beta {
            return alpha;
        }

        // Either the node is new and its moves are in poor order, or no move was
        // ever good enough here. Both deserve less effort.
        let poor = (table_move == NO_MOVE) & (depth >= self.memory.params.iir_depth) & !(capturing & (list.len() == 1));
        depth -= poor as i32;

        // Only the pruning rules ask for an estimate, so the depths between
        // them do without.
        let shallow = depth <= SHALLOW;
        let mut estimate = 0;
        if !capturing && !PV && (shallow || depth >= self.memory.params.probcut_depth) {
            estimate = self.evaluate::<S>(b, ply);
            if let Some(e) = found {
                let tighter = match e.bound {
                    Bound::Exact => true,
                    Bound::Lower => e.score > estimate,
                    Bound::Upper => e.score < estimate,
                };
                if tighter && !is_decisive(e.score) {
                    estimate = e.score;
                }
            }
            // Without its best move the position is worth less than estimated.
            let prune = excluded == NO_MOVE && !is_decisive(beta);
            let params = &self.memory.params;
            if shallow {
                if prune && estimate - params.rfp_margin * depth >= beta && !has_capture::<S::Opp>(b) {
                    return estimate;
                }
            } else if prune && estimate >= beta {
                // ProbCut: a much shallower search that clears beta by a
                // margin is trusted.
                let raised = beta + params.probcut_base + params.probcut_slope * depth;
                let score = self.search::<S, false>(b, key, clock, depth / 2 - 1, ply, raised - 1, raised, NO_MOVE);
                if self.stopped {
                    return 0;
                }
                if score >= raised {
                    return if is_decisive(score) { beta } else { score };
                }
            }
        }

        // Only now, because most nodes have ended above.
        if !capturing {
            quiets::<S>(b, &mut list);
        }
        self.memory.path[GAME_TAIL + ply] = *b;
        let new_depth = if list.len() == 1 { depth } else { depth - 1 };
        let mut extension = 0;
        if depth >= self.memory.params.singular_depth
            && let Some(e) = found
            && excluded == NO_MOVE
            && list.len() > 1
            && table_move < list.len()
            && e.depth >= depth - 3
            && e.bound != Bound::Upper
            && !is_decisive(e.score)
            && ply < MAX_PLY / 2
        {
            // Is the table move the only good one? If a shallow search of the
            // others stays well below its score, it is searched deeper.
            let target = e.score - self.memory.params.singular_margin * depth / 16;
            let score = self.search::<S, false>(b, key, clock, (depth - 1) / 2, ply, target - 1, target, table_move);
            if self.stopped {
                return 0;
            }
            if score < target {
                extension = 1;
            } else if target >= beta {
                // Two moves seem good enough for a cut-off.
                return target;
            }
        }
        // After ProbCut and the search for a singular move, which change the
        // history.
        let mut order = Order::new();
        let mut top = (0, NO_KEY);
        if list.len() > 1 {
            top = if capturing { order.captures(&list, b) } else { order.quiets::<S, E>(&list, self.memory, ply) };
            top = order.promote(table_move, top);
        }
        if excluded != NO_MOVE {
            top = order.without(excluded);
        }
        let old_alpha = alpha;
        // Asked again for every move, so what does not change is made before.
        let params = &self.memory.params;
        let futile = if capturing || PV || !shallow { i32::MAX } else { estimate + params.futility_base + params.futility_slope * depth };
        let reducing = !capturing && (2..=24).contains(&depth);

        let mut best = -INFINITE;
        let mut best_index = NO_MOVE;
        let mut tried = [MaybeUninit::<u8>::uninit(); MAX_MOVES];
        let mut searched = 0;
        // Every child is made before the one ahead of it is searched, and what
        // it will need of the table arrives during that search.
        let inner = new_depth > 0;
        let (first, second) = top;
        let mut child = self.child::<S>(first, &list, b, clock, inner);
        let mut next = if AHEAD { self.child::<S>(second, &list, b, clock, inner) } else { child };

        loop {
            let index = (child.order & 255) as usize;
            let m = list[index];

            let mut reduction = 0;
            if searched > 0 && best > -EVAL_LIMIT {
                if futile <= alpha {
                    // True for all the other moves as well.
                    break;
                }
                if reducing {
                    let params = &self.memory.params;
                    reduction = self.memory.reductions[depth.min(63) as usize][searched.min(63)] as i32;
                    if PV {
                        reduction -= params.lmr_pv;
                    }
                    reduction -= (self.memory.history.get::<S>(m) * params.lmr_history) >> 10;
                    reduction = (reduction >> 10).clamp(0, (new_depth - 1).max(0));
                }
            }
            tried[searched].write(index as u8);

            let Child { board, clock: child_clock, key: child_key, .. } = child;
            let mut score;
            if searched == 0 {
                // An extension belongs to the table move, which comes first.
                score = -self.search::<S::Opp, PV>(
                    &board,
                    child_key,
                    child_clock,
                    new_depth + extension,
                    ply + 1,
                    -beta,
                    -alpha,
                    NO_MOVE,
                );
            } else {
                if PV {
                    // A null-window search writes no line. If its score is
                    // final, the one of an earlier move must not be taken.
                    self.memory.pv[ply + 1].len = 0;
                }
                let depth = new_depth - reduction;
                score = -self.search::<S::Opp, false>(&board, child_key, child_clock, depth, ply + 1, -alpha - 1, -alpha, NO_MOVE);
                if (score > alpha) & (reduction > 0) {
                    score =
                        -self.search::<S::Opp, false>(&board, child_key, child_clock, new_depth, ply + 1, -alpha - 1, -alpha, NO_MOVE);
                }
                if PV && score > alpha && score < beta {
                    score = -self.search::<S::Opp, true>(&board, child_key, child_clock, new_depth, ply + 1, -beta, -alpha, NO_MOVE);
                }
            }
            if self.stopped {
                return 0;
            }
            searched += 1;

            best = best.max(score);
            if score > alpha {
                best_index = index;
                alpha = score;
                if PV {
                    self.extend_pv(ply, m);
                }
                if score >= beta {
                    if !capturing {
                        // SAFETY: each of the `searched` rounds wrote one.
                        let tried = unsafe { tried.get_unchecked(..searched).assume_init_ref() };
                        self.reward::<S>(&list, tried, depth, ply);
                    }
                    break;
                }
            }
            if !AHEAD {
                next = self.child::<S>(if searched == 1 { second } else { order.below(child.order) }, &list, b, clock, inner);
            }
            if next.order == NO_KEY {
                break;
            }
            child = next;
            if AHEAD {
                next = self.child::<S>(order.below(child.order), &list, b, clock, inner);
            }
        }

        if excluded != NO_MOVE {
            // Not the value of the position.
            return best;
        }
        let bound = if best >= beta {
            Bound::Lower
        } else if best > old_alpha {
            Bound::Exact
        } else {
            Bound::Upper
        };
        self.table.store(key, ply, Entry { score: best, depth, bound, best: best_index });
        best
    }

    /// Resolves captures until the position is quiet, then evaluates it.
    ///
    /// Most nodes of the tree are here. They stay away from the transposition
    /// table: the trees are tiny, and one cache miss costs more than they do.
    fn quiesce<S: Side>(&mut self, b: &Board, clock: Clock, ply: usize, alpha: i32, beta: i32) -> i32 {
        if self.count_node() {
            return 0;
        }
        let seen = self.seen(b, clock, ply);
        if let Some(score) = self.known::<S>(b, clock, ply, seen) {
            return score;
        }
        let capturing = has_capture::<S>(b);
        if !capturing && !has_quiet::<S>(b) {
            return ply as i32 - WIN;
        }
        if let Some(score) = self.settled::<S>(b, capturing, seen, ply) {
            return score;
        }
        if capturing { self.exchange::<S>(b, ply, alpha, beta) } else { self.evaluate::<S>(b, ply) }
    }

    /// The part of `quiesce` for positions with captures, on its own because
    /// about two thirds have none and need no room for lists.
    #[inline(never)]
    fn exchange<S: Side>(&mut self, b: &Board, ply: usize, mut alpha: i32, beta: i32) -> i32 {
        let mut list = MoveList::new();
        captures::<S>(b, &mut list);
        if let [only] = *list {
            return -self.quiesce::<S::Opp>(&b.make::<S>(only), Clock::FRESH, ply + 1, -beta, -alpha);
        }
        let mut order = Order::new();
        let (mut current, second) = order.captures(&list, b);
        let mut next = second;
        let mut best = -INFINITE;
        loop {
            let child = b.make::<S>(list[(current & 255) as usize]);
            let score = -self.quiesce::<S::Opp>(&child, Clock::FRESH, ply + 1, -beta, -alpha);
            if self.stopped {
                return 0;
            }
            best = best.max(score);
            alpha = alpha.max(score);
            if alpha >= beta || next == NO_KEY {
                return best;
            }
            current = next;
            next = order.below(current);
        }
    }

    /// The position after the move with this key of `Order`. `inner` says that it
    /// uses the table. `NO_KEY` gives a child that nobody looks at, which costs
    /// less than a branch.
    #[inline(always)]
    fn child<S: Side>(&self, order: i32, list: &MoveList, b: &Board, clock: Clock, inner: bool) -> Child {
        let m = list[(order & 255) as usize];
        let board = b.make::<S>(m);
        let clock = clock.after(m, &board);
        if !inner {
            return Child { order, board, clock, key: 0 };
        }
        let key = clock.key(hash::<S::Opp>(&board));
        self.table.prefetch(key);
        Child { order, board, clock, key }
    }

    /// The evaluation of a position without captures.
    #[inline(always)]
    fn evaluate<S: Side>(&mut self, b: &Board, ply: usize) -> i32 {
        self.memory.eval.note::<S>(b);
        self.memory.eval.evaluate::<S>(b, ply)
    }

    /// The value of a position that needs no search, given that the side to
    /// move has a move: a repetition, or too deep.
    #[inline(always)]
    fn settled<S: Side>(&mut self, b: &Board, capturing: bool, seen: usize, ply: usize) -> Option<i32> {
        if seen > 0 {
            return Some(DRAW);
        }
        if ply >= MAX_PLY - 1 {
            return Some(if capturing { DRAW } else { self.evaluate::<S>(b, ply) });
        }
        None
    }

    /// How often this position occurred before, on the path or in the game.
    #[inline(always)]
    fn seen(&self, b: &Board, clock: Clock, ply: usize) -> usize {
        if clock.quiet() < 4 { 0 } else { self.repeated(b, clock.quiet() as usize, ply) }
    }

    /// The same for 4 quiet plies or more. Only kings moved in them, so where the
    /// pieces are the same, the kings are.
    #[inline(never)]
    fn repeated(&self, b: &Board, quiet: usize, ply: usize) -> usize {
        let here = GAME_TAIL + ply;
        let before = &self.memory.path[here - quiet.min(DRAW_PLIES as usize)..=here - 4];
        before.iter().rev().step_by(2).filter(|q| q.white == b.white && q.black == b.black).count()
    }

    /// The score of a position that the rules decide.
    #[inline(always)]
    fn known<S: Side>(&self, b: &Board, clock: Clock, ply: usize, seen: usize) -> Option<i32> {
        // No rule applies earlier than this: a third repetition takes 8 plies.
        if clock.0 < 8 { None } else { self.decided::<S>(b, clock, ply, seen) }
    }

    #[inline(never)]
    fn decided<S: Side>(&self, b: &Board, clock: Clock, ply: usize, seen: usize) -> Option<i32> {
        let over = clock.quiet() >= DRAW_PLIES || seen >= 2 || clock.ending() > 0 && clock.ending() >= b.ending();
        over.then(|| if has_move::<S>(b) { DRAW } else { ply as i32 - WIN })
    }

    /// Counts a node; true when the search has to be abandoned.
    ///
    /// One comparison is all: `next_check` is 0 once the search has stopped.
    #[inline(always)]
    fn count_node(&mut self) -> bool {
        self.nodes += 1;
        self.nodes >= self.next_check && self.check_limits()
    }

    #[inline(always)]
    fn extend_pv(&mut self, ply: usize, m: Move) {
        let [line, next] = &mut self.memory.pv[ply..ply + 2] else { unreachable!() };
        line.moves[0] = m;
        line.moves[1..=next.len].copy_from_slice(&next.moves[..next.len]);
        line.len = next.len + 1;
    }

    /// Learns from a cut-off by the last of the `tried` quiet moves, after the
    /// others had failed to bring it.
    fn reward<S: Side>(&mut self, list: &MoveList, tried: &[u8], depth: i32, ply: usize) {
        let Some((&good, failed)) = tried.split_last() else { return };
        let m = list[good as usize];
        let killers = &mut self.memory.killers[ply];
        if killers[0] != m {
            killers[1] = killers[0];
            killers[0] = m;
        }
        let params = &self.memory.params;
        let bonus = (depth * depth * params.history_slope).min(params.history_max);
        self.memory.history.update::<S>(m, bonus);
        for &i in failed {
            self.memory.history.update::<S>(list[i as usize], -bonus);
        }
    }

    fn flush(&mut self) -> u64 {
        let fresh = self.nodes - self.flushed;
        self.flushed = self.nodes;
        self.shared.nodes.0.fetch_add(fresh, Relaxed) + fresh
    }

    #[cold]
    fn check_limits(&mut self) -> bool {
        if self.stopped {
            self.nodes -= 1;
            return true;
        }
        let next = if self.main {
            let total = self.flush();
            if total >= self.budget.nodes
                || self.shared.cancel.is_some_and(|flag| flag.load(Relaxed))
                || self.budget.hard.is_some_and(|t| Instant::now() >= t)
            {
                self.shared.stop.store(true, Relaxed);
            }
            CHECK_INTERVAL.min(self.budget.nodes.saturating_sub(total).max(1))
        } else {
            if self.nodes - self.flushed >= CHECK_INTERVAL {
                self.flush();
            }
            STOP_INTERVAL
        };
        self.stopped = self.shared.stop.load(Relaxed);
        self.next_check = if self.stopped { 0 } else { self.nodes + next };
        self.stopped
    }
}

/// Iterative deepening. Returns the moves, best first.
pub fn search<E: Evaluator>(shared: &Shared, memory: &mut Memory<E>, task: Task, report: impl FnMut(Iteration)) -> Vec<RootMove> {
    let Task { root, game, moves, first_depth, budget, main } = task;
    Searcher::new(shared, memory, budget, main).run(root, game, moves, first_depth, report)
}

/// A position one move further.
#[derive(Clone, Copy)]
struct Child {
    /// The key of the move in `Order`.
    order: i32,
    board: Board,
    clock: Clock,
    /// The table key, or 0 if it does not use the table.
    key: u64,
}

/// Puts moves in order, from the most to the least promising.
///
/// A key is a score with the move's index in its low byte, so no two are equal
/// and the next move is the largest key below the last one. That is a masked
/// maximum, which vectorises, without any writing.
struct Order {
    keys: [MaybeUninit<i32>; MAX_MOVES + LANES],
    /// Number of moves.
    len: usize,
}

/// Below every real key. As the result of a search for a key: there is none.
const NO_KEY: i32 = i32::MIN;
/// Keys are compared in groups; the last group is filled up with `NO_KEY`.
const LANES: usize = 16;

impl Order {
    #[inline(always)]
    const fn new() -> Order {
        Order { keys: [MaybeUninit::uninit(); MAX_MOVES + LANES], len: 0 }
    }

    /// Takes the scores of all moves and returns the two largest keys.
    #[inline(always)]
    fn fill(&mut self, list: &MoveList, score: impl Fn(Move) -> i32) -> (i32, i32) {
        self.len = list.len();
        let (mut largest, mut second) = (NO_KEY, NO_KEY);
        for (i, (slot, &m)) in self.keys.iter_mut().zip(list.iter()).enumerate() {
            let key = score(m) << 8 | i as i32;
            slot.write(key);
            let more = key > largest;
            second = select_unpredictable(more, largest, second.max(key));
            largest = select_unpredictable(more, key, largest);
        }
        self.keys[list.len()..][..LANES].write_copy_of_slice(&[NO_KEY; LANES]);
        (largest, second)
    }

    /// Puts the move at index `first` before all others; an index outside the
    /// list does nothing. Takes and returns the two largest keys.
    #[inline(always)]
    fn promote(&mut self, first: usize, (largest, second): (i32, i32)) -> (i32, i32) {
        if first >= self.len {
            return (largest, second);
        }
        let key = 1 << 30 | first as i32;
        self.keys[first].write(key);
        (key, if (largest & 255) as usize == first { second } else { largest })
    }

    /// Captures of kings first. All take as many pieces.
    #[inline(always)]
    fn captures(&mut self, list: &MoveList, b: &Board) -> (i32, i32) {
        self.fill(list, |m| ((m.captured() & b.kings).count_ones() * 5) as i32 + m.king_after() as i32)
    }

    #[inline(always)]
    fn quiets<S: Side, E>(&mut self, list: &MoveList, memory: &Memory<E>, ply: usize) -> (i32, i32) {
        let killers = memory.killers[ply];
        self.fill(list, |m| {
            let score = memory.history.get::<S>(m);
            let score = if m == killers[1] { 1 << 19 } else { score };
            if m == killers[0] { 1 << 20 } else { score }
        })
    }

    /// Takes a move out and returns the two largest keys that are left.
    #[cold]
    #[inline(never)]
    fn without(&mut self, index: usize) -> (i32, i32) {
        self.keys[index].write(NO_KEY);
        let largest = self.below(i32::MAX);
        (largest, self.below(largest))
    }

    /// The largest key below `last`.
    #[inline(always)]
    fn below(&self, last: i32) -> i32 {
        // SAFETY: `fill` initialised the first `len + LANES` keys.
        let keys = unsafe { self.keys.get_unchecked(..self.len.next_multiple_of(LANES)).assume_init_ref() };
        let mut best = [NO_KEY; LANES];
        for group in keys.as_chunks::<LANES>().0 {
            for (best, &key) in best.iter_mut().zip(group) {
                *best = (*best).max(if key < last { key } else { NO_KEY });
            }
        }
        best.into_iter().fold(NO_KEY, i32::max)
    }
}

/// The legal root moves.
pub fn root_moves(p: &Position) -> Vec<Move> {
    let mut list = MoveList::new();
    match p.side {
        Color::White => generate::<White>(&p.board, &mut list),
        Color::Black => generate::<Black>(&p.board, &mut list),
    };
    list.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::hce::Handcrafted;

    /// The search finds the same draws as the rules in random games with few
    /// pieces.
    #[test]
    fn draws_are_those_of_the_rules() {
        let table = Table::new(64).unwrap();
        let shared = Shared { table: &table, cancel: None, stop: AtomicBool::new(false), nodes: OwnLine(AtomicU64::new(0)) };
        let mut memory = Memory::new(Handcrafted, Params::default());
        let mut seed = 77u64;
        let mut reasons = std::collections::BTreeMap::new();
        for start in ["W:WK46,K47:BK5", "B:WK46,K47,K48:BK5", "W:WK46,K47,38:BK5", "W:WK46,K47,40:BK5,12", "B:WK46,K47,K37:BK5,K6", "W:WK46,K47,K48,45:BK5,K6,K1,35"] {
            for _ in 0..200 {
                let mut p: Position = start.parse().unwrap();
                let (mut history, mut line) = (vec![p], Vec::new());
                let mut clock = Clock::FRESH;
                for ply in 0..MAX_PLY - 1 {
                    memory.path[GAME_TAIL + ply] = p.board;
                    let budget = Budget { depth: 1, nodes: 1, soft: None, hard: None };
                    let s = Searcher::new(&shared, &mut memory, budget, false);
                    let known = match p.side {
                        Color::White => s.known::<White>(&p.board, clock, ply, s.seen(&p.board, clock, ply)),
                        Color::Black => s.known::<Black>(&p.board, clock, ply, s.seen(&p.board, clock, ply)),
                    };
                    let moves = p.legal_moves();
                    let reason = crate::game::draw(&history);
                    let expected = reason.map(|_| if moves.is_empty() { ply as i32 - WIN } else { DRAW });
                    assert_eq!(known, expected, "{p} after {ply} plies");
                    assert_eq!((clock.quiet(), clock.ending()), (p.quiet_plies, p.ending_plies), "{p}");
                    if known.is_some() || moves.is_empty() {
                        *reasons.entry(reason).or_insert(0) += 1;
                        break;
                    }
                    // Games that last: nothing is offered if that is possible.
                    let offers = |m: Move| p.make(m).legal_moves().iter().any(|reply| reply.is_capture());
                    let calm: Vec<Move> = moves.iter().copied().filter(|&m| !offers(m)).collect();
                    let moves = if calm.is_empty() { moves } else { calm };
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    // Half of the time the last move is taken back, for repetitions.
                    let last: Option<Move> = line.len().checked_sub(2).map(|i| line[i]);
                    let back = last.and_then(|o| moves.iter().copied().find(|m| (m.from(), m.to()) == (o.to(), o.from())));
                    let m = back.filter(|_| seed >> 63 == 0).unwrap_or(moves[(seed >> 33) as usize % moves.len()]);
                    p = p.make(m);
                    clock = clock.after(m, &p.board);
                    line.push(m);
                    history.push(p);
                }
            }
        }
        // The three reasons, and the games without a draw.
        assert_eq!(reasons.len(), 4, "{reasons:?}");
    }
}
