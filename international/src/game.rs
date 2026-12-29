//! When a game is over. The rules are those of the game's `rules.ts`, `inter`:
//! the third repetition, 25 king moves each without a capture, and against a
//! lone king 16 moves each with three pieces, 5 with fewer.

use crate::{Color, Position};

/// Why the game is drawn at the last position of its history. The caller first
/// awards a win when there is no legal reply.
pub fn draw(history: &[Position]) -> Option<&'static str> {
    let p = history.last()?;
    if p.quiet_plies >= crate::board::DRAW_PLIES {
        return Some("25 king moves each without capture");
    }
    let since = history.len().saturating_sub(p.quiet_plies as usize + 1);
    if history[since..].iter().filter(|q| q.side == p.side && q.board == p.board).count() >= 3 {
        return Some("threefold repetition");
    }
    p.expired().then_some("ending against a lone king")
}

pub fn result(history: &[Position]) -> Option<&'static str> {
    let p = history.last()?;
    if p.legal_moves().is_empty() {
        return Some(if p.side == Color::White { "Black wins" } else { "White wins" });
    }
    draw(history)
}
