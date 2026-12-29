//! Legal move generation.
//!
//! Captures are mandatory, so a position has either only captures or only
//! quiet moves. Any complete capture sequence may be chosen; captured pieces
//! stay on the board until the sequence ends; a man that reaches the last rank
//! while capturing goes on as a king at once.
//!
//! Every list holds each distinct *outcome* once (see [`Move`]).
//!
//! With the feature `bresil` the rules are Brazilian: only the captures that
//! take the most pieces are legal, and a man is crowned only if its capture
//! *ends* on the last rank.
//!
//! With `espagne`, `angleterre` or `italie` men capture forward only, so a man
//! that reaches the last rank stops there and is crowned. In England and Italy
//! a king moves and jumps one square; in Italy a man cannot take a king. What
//! must be taken: anything in England, the most pieces and then the most kings
//! in Spain, and in Italy the most pieces, then with a king, then the most
//! kings, then the earliest king.

use crate::bitboard::{Bits, FILE_A, FILE_H, INNER, RAY, neighbour};
use crate::board::{Black, Board, Color, Position, Side, White};
use crate::moves::{Move, MoveList};
use crate::tables::line_entry;

/// Brazilian rules instead of Russian ones.
pub const BRESIL: bool = cfg!(feature = "bresil");
/// Spanish rules.
pub const ESPAGNE: bool = cfg!(feature = "espagne");
/// English rules, also those of the United States.
pub const ANGLETERRE: bool = cfg!(feature = "angleterre");
/// Italian rules.
pub const ITALIE: bool = cfg!(feature = "italie");
const _: () = assert!(BRESIL as u8 + ESPAGNE as u8 + ANGLETERRE as u8 + ITALIE as u8 <= 1, "one country at a time");
/// A man that reaches the last rank while capturing goes on as a king.
pub const CROWNED_AT_ONCE: bool = !(BRESIL || ESPAGNE || ANGLETERRE || ITALIE);
/// Men capture backward too.
const BACKWARD: bool = BRESIL || CROWNED_AT_ONCE;
/// Kings move over any distance.
pub const FLYING: bool = !(ANGLETERRE || ITALIE);

/// Squares from which a man could jump, one set per direction (in the order
/// of `bitboard::step`), whether or not a man stands there.
#[inline(always)]
fn jump_origins(enemy: u32, empty: u32) -> [u32; 4] {
    let e = enemy & INNER;
    [
        (e & empty.rotate_right(7)).rotate_right(7),
        (e & empty.rotate_right(1)).rotate_right(1),
        (e & empty.rotate_left(7)).rotate_left(7),
        (e & empty.rotate_left(1)).rotate_left(1),
    ]
}

/// `jump_origins` for the men of `S`: only the directions and the enemies that
/// they can take.
#[inline(always)]
fn man_jump_origins<S: Side>(b: &Board) -> [u32; 4] {
    let all = jump_origins(prey::<S>(b), !b.occupied());
    if BACKWARD {
        all
    } else if S::WHITE {
        [all[0], all[1], 0, 0]
    } else {
        [0, 0, all[2], all[3]]
    }
}

/// The enemies that a man of `S` can take.
#[inline(always)]
fn prey<S: Side>(b: &Board) -> u32 {
    if ITALIE { b.enemy::<S>() & !b.kings } else { b.enemy::<S>() }
}

#[inline(always)]
fn union(sets: [u32; 4]) -> u32 {
    sets[0] | sets[1] | sets[2] | sets[3]
}

/// Enemy pieces a king on `sq` can jump right now.
#[inline(always)]
fn king_targets(sq: u32, occ: u32, enemy: u32) -> u32 {
    (line_entry(sq, 0, occ).targets | line_entry(sq, 1, occ).targets) & enemy
}

/// Squares reached by quiet moves of men, as (left step, right step).
#[inline(always)]
fn man_targets<S: Side>(men: u32, empty: u32) -> (u32, u32) {
    if S::WHITE {
        (men.rotate_left(7) & empty & !FILE_H, men.rotate_left(1) & empty & !FILE_A)
    } else {
        (men.rotate_right(1) & empty & !FILE_H, men.rotate_right(7) & empty & !FILE_A)
    }
}

/// Whether the side `S` has a capture.
#[inline(always)]
pub fn has_capture<S: Side>(b: &Board) -> bool {
    let (own, enemy, occ) = (b.own::<S>(), b.enemy::<S>(), b.occupied());
    if own & !b.kings & union(man_jump_origins::<S>(b)) != 0 {
        return true;
    }
    if !FLYING {
        return own & b.kings & union(jump_origins(enemy, !occ)) != 0;
    }
    Bits(own & b.kings).any(|sq| king_targets(sq, occ, enemy) != 0)
}

/// Whether the side `S` could make a quiet move if it had no capture.
#[inline(always)]
pub fn has_quiet<S: Side>(b: &Board) -> bool {
    let occ = b.occupied();
    let (l, r) = man_targets::<S>(b.own::<S>() & !b.kings, !occ);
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

/// Appends all captures; returns whether there are any.
#[inline(always)]
pub fn captures<S: Side>(b: &Board, list: &mut MoveList) -> bool {
    list_or_count_captures::<S, true>(b, list).0
}

/// Lists the captures of `S`. With `LIST` off, single jumps by men are only
/// counted, in the second result.
#[inline(always)]
fn list_or_count_captures<S: Side, const LIST: bool>(b: &Board, list: &mut MoveList) -> (bool, u32) {
    let (own, enemy, occ) = (b.own::<S>(), b.enemy::<S>(), b.occupied());
    let men = own & !b.kings;
    let origins = man_jump_origins::<S>(b);
    let any = union(origins);
    let mut found = false;
    let mut counted = 0;
    let start = list.len();

    if men & any != 0 {
        found = true;
        // Where the number of captured pieces does not decide alone, all are listed.
        counted = if LIST || ESPAGNE || ITALIE {
            men_captures::<S, true>(men, origins, prey::<S>(b), occ, list)
        } else {
            men_captures::<S, false>(men, origins, prey::<S>(b), occ, list)
        };
    }
    if !FLYING {
        let kings = own & b.kings & union(jump_origins(enemy, !occ));
        if ITALIE {
            italian_choice(kings, b.kings, enemy, occ, list, start);
        } else {
            for sq in Bits(kings) {
                Sequence::new(sq, occ, enemy, list).step_king(1 << sq, 0);
            }
        }
        return (found | (kings != 0), counted);
    }
    for sq in Bits(own & b.kings) {
        let targets = king_targets(sq, occ, enemy);
        if targets != 0 {
            found = true;
            king_captures(sq, targets, enemy, occ, list);
        }
    }
    if ESPAGNE && list.len() - start > 1 {
        list.keep_largest(start, b.kings);
    }
    if BRESIL && list.len() - start + counted as usize > 1 && list.keep_largest(start, 0) > 1 {
        // The counted ones are single jumps.
        counted = 0;
    }
    (found, counted)
}

/// Captures by men. The first jump is done for all men at once, and so is the
/// question whether it can continue: the only square the jump vacates is the
/// origin, and from the landing square the origin is reachable only over the
/// piece just captured. So `origins` of the unchanged board is exact here, and
/// only real multi-jumps and promotions need the recursive search.
#[inline(never)]
fn men_captures<S: Side, const LIST: bool>(men: u32, origins: [u32; 4], enemy: u32, occ: u32, list: &mut MoveList) -> u32 {
    let continues = union(origins) | S::PROMOTION;
    let landings = [
        (men & origins[0]).rotate_left(14),
        (men & origins[1]).rotate_left(2),
        (men & origins[2]).rotate_right(14),
        (men & origins[3]).rotate_right(2),
    ];
    if LIST && union(landings) & continues == 0 {
        // Single jumps only, and most often a single one: a loop for every
        // direction would mispredict which of them it is.
        let mut jumps = landings.iter().rev().fold(0, |set, &l| set << 32 | l as u128);
        while jumps != 0 {
            list.push(SINGLE_JUMPS[jumps.trailing_zeros() as usize % 128]);
            jumps &= jumps - 1;
        }
        return 0;
    }
    let mut counted = 0;
    for (dir, (landings, (over, back))) in landings.into_iter().zip(JUMP_OFFSETS).enumerate() {
        let ends = landings & !continues;
        if LIST {
            for to in Bits(ends) {
                let mid = 1u32.wrapping_shl(to.wrapping_add(over));
                let from = to.wrapping_add(back) & 31;
                list.push(Move::new(from, to, mid, false, true));
            }
        } else {
            counted += ends.count_ones();
        }
        for to in Bits(landings & continues) {
            let mid = 1u32.wrapping_shl(to.wrapping_add(over));
            let from = to.wrapping_add(back) & 31;
            let mut seq = Sequence::new(from, occ, enemy, list);
            if CROWNED_AT_ONCE && (S::PROMOTION >> to) & 1 != 0 {
                seq.promoted(1 << to, dir & 1, mid);
            } else {
                seq.man::<S>(1 << to, mid);
            }
        }
    }
    counted
}

/// Offsets from the landing square back to the captured piece and to the
/// origin, modulo 32, by direction.
const JUMP_OFFSETS: [(u32, u32); 4] = [(25, 18), (31, 30), (7, 14), (1, 2)];

/// Jumps of men that end at once, by direction and landing square.
static SINGLE_JUMPS: [Move; 128] = {
    let mut table = [Move::NONE; 128];
    let mut i = 0;
    while i < 128 {
        let (to, (over, back)) = (i % 32, JUMP_OFFSETS[i as usize / 32]);
        table[i as usize] = Move::new((to + back) % 32, to, 1 << ((to + over) % 32), false, true);
        i += 1;
    }
    table
};

#[inline(never)]
fn king_captures(from: u32, targets: u32, enemy: u32, occ: u32, list: &mut MoveList) {
    let mut seq = Sequence::new(from, occ, enemy, list);
    for (dir, rays) in RAY.iter().enumerate() {
        let target = targets & rays[from as usize];
        if target != 0 {
            seq.king(target, dir, 0);
        }
    }
}

/// Appends the captures of the Italian kings on `kings` to those of the men,
/// which stand from `start` on, and keeps the best of all.
#[inline(never)]
fn italian_choice(kings: u32, all_kings: u32, enemy: u32, occ: u32, list: &mut MoveList, start: usize) {
    let by_men = if list.len() > start { list.keep_largest(start, 0) } else { 0 };
    let mut best = Best { key: 0, start: list.len(), kings: all_kings };
    for sq in Bits(kings) {
        Sequence::new(sq, occ, enemy, list).italian_king(1 << sq, 0, Best::NO_KING, &mut best);
    }
    let by_kings = best.key >> 12;
    if by_kings == 0 {
        return;
    }
    // With as many pieces the king has to take.
    if by_kings >= by_men {
        list.remove(start, best.start);
    } else {
        list.truncate(best.start);
    }
}

/// The best captures by kings so far, listed from `start` on.
struct Best {
    /// Pieces, then kings among them, then how early the first king comes.
    key: u32,
    start: usize,
    kings: u32,
}

impl Best {
    /// The place of the first king in a capture without any.
    const NO_KING: u32 = 63;
}

/// Appends all quiet moves to a list without captures. Only legal when there
/// is no capture.
///
/// The list cannot overflow, whatever the board: `k` own pieces leave at most
/// `32 - k` empty squares, and none reaches more than 13 of them, so there are
/// at most `19 * 13 = 247` moves.
#[inline(always)]
pub fn quiets<S: Side>(b: &Board, list: &mut MoveList) {
    man_quiets::<S>(b, list);
    let occ = b.occupied();
    for from in Bits(b.own::<S>() & b.kings) {
        for to in Bits(king_reach(from, occ)) {
            list.push(Move::new(from, to, 0, true, false));
        }
    }
}

/// The quiet moves of men alone; they come first in `quiets`.
#[inline(always)]
pub fn man_quiets<S: Side>(b: &Board, list: &mut MoveList) {
    assert!(list.is_empty());
    let (left, right) = man_targets::<S>(b.own::<S>() & !b.kings, !b.occupied());
    // One loop for both directions: how often it runs is hard to predict.
    let mut targets = left as u64 | (right as u64) << 32;
    while targets != 0 {
        list.push(MAN_QUIETS[S::COLOR as usize][targets.trailing_zeros() as usize]);
        targets &= targets - 1;
    }
}

/// Quiet moves of men, by side and destination, steps to the right 32 after
/// those to the left.
static MAN_QUIETS: [[Move; 64]; 2] = [man_quiet_table::<White>(), man_quiet_table::<Black>()];

const fn man_quiet_table<S: Side>() -> [Move; 64] {
    let mut table = [Move::NONE; 64];
    let mut i = 0;
    while i < 64 {
        let to = i % 32;
        let back = if S::WHITE { [7, 1] } else { [31, 25] }[i as usize / 32];
        table[i as usize] = Move::new((to + 32 - back) % 32, to, 0, S::PROMOTION >> to & 1 != 0, true);
        i += 1;
    }
    table
}

/// Squares a king on `sq` slides to.
#[inline(always)]
pub fn king_reach(sq: u32, occ: u32) -> u32 {
    if !FLYING {
        return NEIGHBOURS[sq as usize & 31] & !occ;
    }
    line_entry(sq, 0, occ).reach | line_entry(sq, 1, occ).reach
}

/// The squares one step away.
static NEIGHBOURS: [u32; 32] = {
    let mut table = [0; 32];
    let mut i = 0;
    while i < 128 {
        let to = neighbour(i / 4, i as usize % 4);
        if to < 32 {
            table[i as usize / 4] |= 1 << to;
        }
        i += 1;
    }
    table
};

/// Number of legal moves, without listing the quiet ones.
#[inline(always)]
pub fn count_moves<S: Side>(b: &Board, list: &mut MoveList) -> u64 {
    list.clear();
    let (found, counted) = list_or_count_captures::<S, false>(b, list);
    if found {
        return list.len() as u64 + counted as u64;
    }
    let occ = b.occupied();
    let own = b.own::<S>();
    let (l, r) = man_targets::<S>(own & !b.kings, !occ);
    let mut n = l.count_ones() + r.count_ones();
    for sq in Bits(own & b.kings) {
        n += king_reach(sq, occ).count_ones();
    }
    n as u64
}

/// One capturing piece: the part of the state that is fixed for its sequences.
struct Sequence<'a> {
    from: u32,
    /// Occupancy without the capturing piece. Captured pieces stay in it.
    occ: u32,
    enemy: u32,
    list: &'a mut MoveList,
}

impl<'a> Sequence<'a> {
    #[inline(always)]
    fn new(from: u32, occ: u32, enemy: u32, list: &'a mut MoveList) -> Self {
        Sequence { from, occ: occ & !(1 << from), enemy, list }
    }

    /// Continues a man standing on the single bit `at`.
    fn man<S: Side>(&mut self, at: u32, captured: u32) {
        let targets = self.enemy & INNER & !captured;
        let empty = !self.occ;
        let mut stopped = true;
        macro_rules! jump {
            ($rotate:ident, $n:literal, $line:literal) => {
                let mid = at.$rotate($n) & targets;
                let land = mid.$rotate($n) & empty;
                if land != 0 {
                    stopped = false;
                    if CROWNED_AT_ONCE && land & S::PROMOTION != 0 {
                        self.promoted(land, $line, captured | mid);
                    } else {
                        self.man::<S>(land, captured | mid);
                    }
                }
            };
        }
        if BACKWARD || S::WHITE {
            jump!(rotate_left, 7, 0);
            jump!(rotate_left, 1, 1);
        }
        if BACKWARD || !S::WHITE {
            jump!(rotate_right, 7, 0);
            jump!(rotate_right, 1, 1);
        }
        if stopped {
            self.emit(at.trailing_zeros(), captured, !CROWNED_AT_ONCE && at & S::PROMOTION != 0);
        }
    }

    /// Where a king on the bit `at` that moves one square can jump: the pieces
    /// it takes and the squares behind them, 0 where it cannot.
    #[inline(always)]
    fn steps(&self, at: u32, captured: u32) -> [(u32, u32); 4] {
        let targets = self.enemy & INNER & !captured;
        let empty = !self.occ;
        let over = [at.rotate_left(7), at.rotate_left(1), at.rotate_right(7), at.rotate_right(1)].map(|mid| mid & targets);
        [
            (over[0], over[0].rotate_left(7) & empty),
            (over[1], over[1].rotate_left(1) & empty),
            (over[2], over[2].rotate_right(7) & empty),
            (over[3], over[3].rotate_right(1) & empty),
        ]
    }

    /// Continues an English king.
    fn step_king(&mut self, at: u32, captured: u32) {
        let mut stopped = true;
        for (over, land) in self.steps(at, captured) {
            if land != 0 {
                stopped = false;
                self.step_king(land, captured | over);
            }
        }
        if stopped {
            self.emit(at.trailing_zeros(), captured, true);
        }
    }

    /// Continues an Italian king; `first` is the number of pieces it took
    /// before the first king.
    fn italian_king(&mut self, at: u32, captured: u32, first: u32, best: &mut Best) {
        let mut stopped = true;
        let count = captured.count_ones();
        for (over, land) in self.steps(at, captured) {
            if land != 0 {
                stopped = false;
                let first = if first == Best::NO_KING && over & best.kings != 0 { count } else { first };
                self.italian_king(land, captured | over, first, best);
            }
        }
        if stopped {
            let key = count << 12 | (captured & best.kings).count_ones() << 6 | (Best::NO_KING - first);
            if key > best.key {
                best.key = key;
                self.list.truncate(best.start);
            }
            if key == best.key {
                self.emit(at.trailing_zeros(), captured, true);
            }
        }
    }

    /// A man has just landed on the last rank along `line`: it is a king now.
    /// The line it came from ends here, so only the other one can go on.
    fn promoted(&mut self, at: u32, line: usize, captured: u32) {
        let sq = at.trailing_zeros();
        let other = line ^ 1;
        let targets = line_entry(sq, other, self.occ).targets & self.enemy & !captured;
        if targets == 0 {
            return self.emit(sq, captured, true);
        }
        for dir in [other, other + 2] {
            let target = targets & RAY[dir][sq as usize];
            if target != 0 {
                self.king(target, dir, captured);
            }
        }
    }

    /// A king jumps the single piece `target` in direction `dir`.
    ///
    /// All landing squares are handled together: a further piece on the same
    /// line is reachable from every one of them and is visited once, and the
    /// crossing line is looked up for each.
    fn king(&mut self, target: u32, dir: usize, captured: u32) {
        let captured = captured | target;
        let free = self.enemy & !captured;
        let line = dir & 1;
        let other = line ^ 1;
        let over = target.trailing_zeros();
        let beyond = RAY[dir][over as usize];
        let e = line_entry(over, line, self.occ);
        let landings = e.reach & beyond;
        let ahead = e.targets & beyond & free;
        let mut stopped = true;
        if ahead != 0 {
            stopped = false;
            self.king(ahead, dir, captured);
        }
        for sq in Bits(landings) {
            let targets = line_entry(sq, other, self.occ).targets & free;
            if targets != 0 {
                stopped = false;
                for d in [other, other + 2] {
                    let t = targets & RAY[d][sq as usize];
                    if t != 0 {
                        self.king(t, d, captured);
                    }
                }
            }
        }
        if stopped {
            for sq in Bits(landings) {
                self.emit(sq, captured, true);
            }
        }
    }

    #[inline(always)]
    fn emit(&mut self, to: u32, captured: u32, king_after: bool) {
        let m = Move::new(self.from, to, captured, king_after, true);
        // Different paths to one outcome need a closed loop, which takes at
        // least four captures.
        if captured.count_ones() >= 4 && self.list.contains(&m) {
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
