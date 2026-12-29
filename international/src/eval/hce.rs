//! Hand-written evaluation: material, advancement and king placement. The
//! default when no network file is given.

use crate::bitboard::{MAIN_ROAD, RANKS, turned};
use crate::board::{Board, Side};
use crate::eval::Evaluator;

#[derive(Clone, Copy, Debug)]
pub struct Handcrafted;

const KING: i32 = 300;
const ADVANCE: [i32; 10] = [5, 0, 2, 4, 6, 9, 13, 18, 26, 0];

impl Handcrafted {
    /// White's view of one side whose men move up.
    #[inline(always)]
    fn side(men: u64, kings: u64) -> i32 {
        let mut s = 100 * men.count_ones() as i32 + KING * kings.count_ones() as i32;
        for (rank, v) in ADVANCE.iter().enumerate() {
            s += v * (men & RANKS[rank]).count_ones() as i32;
        }
        s + 12 * (kings & MAIN_ROAD).count_ones() as i32
    }
}

impl Evaluator for Handcrafted {
    #[inline(always)]
    fn evaluate<S: Side>(&mut self, b: &Board, _ply: usize) -> i32 {
        let white = Self::side(b.white & !b.kings, b.white & b.kings);
        let black = Self::side(turned(b.black & !b.kings), turned(b.black & b.kings));
        let score = white - black;
        ((if S::WHITE { score } else { -score }) + 5).clamp(-6000, 6000)
    }
}
