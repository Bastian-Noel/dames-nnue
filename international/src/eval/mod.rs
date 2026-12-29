//! Static evaluation.
//!
//! An evaluator is owned by one search thread. `evaluate` takes the board and
//! the ply it stands at; the ply is only a hint where to keep incremental
//! state. Because a cached state remembers the board it belongs to, the
//! search never has to announce moves, and skipped or abandoned nodes cannot
//! corrupt anything.

pub mod hce;
pub mod nnue;
mod simd;
#[cfg(feature = "visited")]
pub mod visited;

use crate::board::{Board, Side};

pub trait Evaluator {
    /// Score from the point of view of `S`, the side to move, strictly inside
    /// `±EVAL_LIMIT`. Only called when `S` has no capture.
    fn evaluate<S: Side>(&mut self, b: &Board, ply: usize) -> i32;

    /// Says that the search uses what `evaluate` says about `b`: `Visited`
    /// counts on it.
    #[inline(always)]
    fn note<S: Side>(&mut self, _b: &Board) {}
}
