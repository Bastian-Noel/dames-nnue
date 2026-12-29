//! Legal move generation by the rules of international draughts.
//!
//! Captures are mandatory, and only those that take the most pieces are legal,
//! a king counting as one. Captured pieces stay on the board until the
//! sequence ends. Men capture backward too; a man is crowned only if its move
//! *ends* on the last rank. Kings move and capture over any distance.
//!
//! Every list holds each distinct *outcome* once (see [`Move`]).

use crate::bitboard::{BOARD, Bits, RAY, STEPS, step};
use crate::board::{Black, Board, Color, Position, Side, White};
use crate::moves::{Move, MoveList};

/// Squares from which a man could jump, one set per direction, whether or not
/// a man stands there.
#[inline(always)]
fn jump_origins(enemy: u64, empty: u64) -> [u64; 4] {
    [
        (enemy & empty >> STEPS[0]) >> STEPS[0],
        (enemy & empty >> STEPS[1]) >> STEPS[1],
        (enemy & empty << STEPS[2]) << STEPS[2],
        (enemy & empty << STEPS[3]) << STEPS[3],
    ]
}

#[inline(always)]
fn union(sets: [u64; 4]) -> u64 {
    sets[0] | sets[1] | sets[2] | sets[3]
}

/// Along a ray from `sq`: the first piece, 0 if there is none, and the empty
/// squares before it.
#[inline(always)]
fn look(sq: u32, dir: usize, occ: u64) -> (u64, u64) {
    let ray = RAY[dir & 3][(sq & 63) as usize];
    let pieces = ray & occ;
    if dir < 2 {
        let first = pieces & pieces.wrapping_neg();
        (first, ray & first.wrapping_sub(1))
    } else {
        // 0 without a piece; twice the bit less one is then all ones.
        let first = (1u64 << 63).checked_shr(pieces.leading_zeros()).unwrap_or(0);
        (first, ray & !(first << 1).wrapping_sub((first != 0) as u64))
    }
}

/// The enemy that a king on `sq` can jump in a direction, or 0.
#[inline(always)]
fn target(sq: u32, dir: usize, occ: u64, enemy: u64) -> u64 {
    let (first, _) = look(sq, dir, occ);
    let behind = step(first, dir) & BOARD & !occ;
    if behind != 0 { first & enemy } else { 0 }
}

/// Squares a king on `sq` slides to.
#[inline(always)]
pub fn king_reach(sq: u32, occ: u64) -> u64 {
    look(sq, 0, occ).1 | look(sq, 1, occ).1 | look(sq, 2, occ).1 | look(sq, 3, occ).1
}

#[inline(always)]
fn king_can_jump(sq: u32, occ: u64, enemy: u64) -> bool {
    (target(sq, 0, occ, enemy) | target(sq, 1, occ, enemy) | target(sq, 2, occ, enemy) | target(sq, 3, occ, enemy)) != 0
}

/// Squares reached by quiet moves of men, by the two directions.
#[inline(always)]
fn man_targets<S: Side>(men: u64, empty: u64) -> (u64, u64) {
    if S::WHITE {
        (men << STEPS[0] & empty, men << STEPS[1] & empty)
    } else {
        (men >> STEPS[2] & empty, men >> STEPS[3] & empty)
    }
}

/// Whether the side `S` has a capture.
#[inline(always)]
pub fn has_capture<S: Side>(b: &Board) -> bool {
    let (own, enemy, occ) = (b.own::<S>(), b.enemy::<S>(), b.occupied());
    own & !b.kings & union(jump_origins(enemy, BOARD & !occ)) != 0
        || Bits(own & b.kings).any(|sq| king_can_jump(sq, occ, enemy))
}

/// Whether the side `S` could make a quiet move if it had no capture.
#[inline(always)]
pub fn has_quiet<S: Side>(b: &Board) -> bool {
    let occ = b.occupied();
    let (l, r) = man_targets::<S>(b.own::<S>() & !b.kings, BOARD & !occ);
    l | r != 0 || Bits(b.own::<S>() & b.kings).any(|sq| king_reach(sq, occ) != 0)
}

/// Whether the side `S` has any legal move.
#[inline(always)]
pub fn has_move<S: Side>(b: &Board) -> bool {
    has_quiet::<S>(b) || has_capture::<S>(b)
}

/// Fills `list` with the legal moves of `S`; returns whether they are captures.
#[inline(always)]
pub fn generate<S: Side>(b: &Board, list: &mut MoveList) -> bool {
    list.clear();
    if captures::<S>(b, list) {
        return true;
    }
    quiets::<S>(b, list);
    false
}

/// Fills an empty list with the captures; returns whether there are any.
#[inline(always)]
pub fn captures<S: Side>(b: &Board, list: &mut MoveList) -> bool {
    let (own, enemy, occ) = (b.own::<S>(), b.enemy::<S>(), b.occupied());
    let men = own & !b.kings;
    let origins = jump_origins(enemy, BOARD & !occ);
    let able = men & union(origins);
    let kings = own & b.kings;
    if able == 0 && kings == 0 {
        return false;
    }
    let mut best = 0;
    if able != 0 {
        best = men_captures::<S>(men, origins, enemy, occ, list);
    }
    if kings != 0 {
        for sq in Bits(kings) {
            if king_can_jump(sq, occ, enemy) {
                best = king_captures(sq, enemy, occ, best, list);
            }
        }
    }
    best != 0
}

/// Captures by men. The first jump is done for all men at once, and so is the
/// question whether it can continue: the only square the jump vacates is the
/// origin, and from the landing square the origin is reachable only over the
/// piece just captured. So `origins` of the unchanged board is exact here, and
/// only real multi-jumps need the recursive search. Returns the number of
/// pieces that must be taken.
#[inline(never)]
fn men_captures<S: Side>(men: u64, origins: [u64; 4], enemy: u64, occ: u64, list: &mut MoveList) -> u32 {
    let able = union(origins);
    let landings: [u64; 4] = core::array::from_fn(|dir| {
        let jumping = men & origins[dir];
        if dir < 2 { jumping << (2 * STEPS[dir]) } else { jumping >> (2 * STEPS[dir]) }
    });
    let more = union(landings) & able != 0;
    let mut best = 1;
    if more {
        for (dir, landings) in landings.into_iter().enumerate() {
            for to in Bits(landings & able) {
                let (over, from) = behind(to, dir);
                let mut seq = Sequence::new(from, occ, enemy, best, list);
                seq.man::<S>(1 << to, 1 << over, 1);
                best = seq.best;
            }
        }
    } else {
        for (dir, landings) in landings.into_iter().enumerate() {
            for to in Bits(landings) {
                let (over, from) = behind(to, dir);
                list.push(Move::new(from, to, 1 << over, S::PROMOTION >> to & 1 != 0, true));
            }
        }
    }
    best
}

/// The square jumped over and the origin of a jump that lands on `to`.
#[inline(always)]
fn behind(to: u32, dir: usize) -> (u32, u32) {
    let n = STEPS[dir];
    if dir < 2 { (to - n, to - 2 * n) } else { (to + n, to + 2 * n) }
}

#[inline(never)]
fn king_captures(from: u32, enemy: u64, occ: u64, best: u32, list: &mut MoveList) -> u32 {
    let mut seq = Sequence::new(from, occ, enemy, best, list);
    for dir in 0..4 {
        let target = target(from, dir, seq.occ, enemy);
        if target != 0 {
            seq.king(target, dir, 0, 0);
        }
    }
    seq.best
}

/// Appends all quiet moves to an empty list. Only legal when there is no
/// capture.
#[inline(always)]
pub fn quiets<S: Side>(b: &Board, list: &mut MoveList) {
    let occ = b.occupied();
    let (left, right) = man_targets::<S>(b.own::<S>() & !b.kings, BOARD & !occ);
    for (targets, n) in [(left, STEPS[0]), (right, STEPS[1])] {
        for to in Bits(targets) {
            let from = if S::WHITE { to - n } else { to + n };
            list.push(Move::new(from, to, 0, S::PROMOTION >> to & 1 != 0, true));
        }
    }
    for from in Bits(b.own::<S>() & b.kings) {
        for to in Bits(king_reach(from, occ)) {
            list.push(Move::new(from, to, 0, true, false));
        }
    }
}

/// One capturing piece: the part of the state that is fixed for its sequences.
struct Sequence<'a> {
    from: u32,
    /// Occupancy without the capturing piece. Captured pieces stay in it.
    occ: u64,
    enemy: u64,
    /// The most pieces taken so far; the list has no captures of fewer.
    best: u32,
    list: &'a mut MoveList,
}

impl<'a> Sequence<'a> {
    #[inline(always)]
    fn new(from: u32, occ: u64, enemy: u64, best: u32, list: &'a mut MoveList) -> Self {
        Sequence { from, occ: occ & !(1 << from), enemy, best, list }
    }

    /// Continues a man standing on the single bit `at`.
    fn man<S: Side>(&mut self, at: u64, captured: u64, count: u32) {
        let targets = self.enemy & !captured;
        let empty = BOARD & !self.occ;
        let mut stopped = true;
        for dir in 0..4 {
            let over = step(at, dir) & targets;
            let land = step(over, dir) & empty;
            if land != 0 {
                stopped = false;
                self.man::<S>(land, captured | over, count + 1);
            }
        }
        if stopped {
            self.emit(at.trailing_zeros(), captured, count, at & S::PROMOTION != 0);
        }
    }

    /// A king jumps the single piece `target` in direction `dir`.
    ///
    /// All landing squares are handled together: a further piece on the same
    /// line is reachable from every one of them and is visited once, and the
    /// crossing line is looked up for each.
    fn king(&mut self, target_bit: u64, dir: usize, captured: u64, count: u32) {
        let captured = captured | target_bit;
        let count = count + 1;
        let free = self.enemy & !captured;
        let over = target_bit.trailing_zeros();
        let (next, landings) = look(over, dir, self.occ);
        let mut stopped = true;
        if next & free != 0 && step(next, dir) & BOARD & !self.occ != 0 {
            stopped = false;
            self.king(next, dir, captured, count);
        }
        for sq in Bits(landings) {
            for d in [dir ^ 1, dir ^ 3] {
                let t = target(sq, d, self.occ, free);
                if t != 0 {
                    stopped = false;
                    self.king(t, d, captured, count);
                }
            }
        }
        if stopped && count >= self.best {
            for sq in Bits(landings) {
                self.emit(sq, captured, count, true);
            }
        }
    }

    #[inline(always)]
    fn emit(&mut self, to: u32, captured: u64, count: u32, king_after: bool) {
        if count < self.best {
            return;
        }
        if count > self.best {
            self.best = count;
            self.list.clear();
        }
        let m = Move::new(self.from, to, captured, king_after, true);
        // Different paths to one outcome need a closed loop, which takes at
        // least four captures.
        if count >= 4 && self.list.contains(&m) {
            return;
        }
        self.list.push(m);
    }
}

/// Legal moves of a position whose side to move is only known at run time.
pub fn legal_moves(p: &Position, list: &mut MoveList) -> bool {
    match p.side {
        Color::White => generate::<White>(&p.board, list),
        Color::Black => generate::<Black>(&p.board, list),
    }
}
