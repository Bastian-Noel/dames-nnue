//! Score scale shared by the evaluation and the search.
//!
//! Evaluations measure winning chances: the expected result of a position with
//! score `s` is `1 / (1 + exp(-s / 100))`, so 100 points mean 73%.
//!
//! Everything fits in 14 bits signed so that a transposition entry stays 8
//! bytes: `WIN - ply` when the opponent has no move at `ply`, and evaluations
//! up to `EVAL_LIMIT`.

pub const MAX_PLY: usize = 128;
pub const INFINITE: i32 = 8100;
pub const WIN: i32 = 8000;
pub const EVAL_LIMIT: i32 = 6500;
pub const DRAW: i32 = 0;

/// Whether a score is a proven result rather than an estimate.
#[inline(always)]
pub const fn is_decisive(score: i32) -> bool {
    score > EVAL_LIMIT || score < -EVAL_LIMIT
}

/// What a score loses with every ply from the root.
#[inline(always)]
pub const fn per_ply(score: i32) -> i32 {
    if -EVAL_LIMIT <= score && score <= EVAL_LIMIT {
        return 0;
    }
    if score < 0 { -1 } else { 1 }
}
