//! Move generator node counts. Draw rules are ignored; a side without moves
//! is a leaf with no children.

use crate::board::{Black, Board, Color, Position, Side, White};
use crate::movegen::generate;
use crate::moves::MoveList;

pub fn perft(p: &Position, depth: u32) -> u64 {
    match p.side {
        Color::White => run::<White>(&p.board, depth),
        Color::Black => run::<Black>(&p.board, depth),
    }
}

fn run<S: Side>(b: &Board, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    let mut list = MoveList::new();
    generate::<S>(b, &mut list);
    if depth == 1 {
        return list.len() as u64;
    }
    list.iter().map(|&m| run::<S::Opp>(&b.make::<S>(m), depth - 1)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The published counts of the initial position.
    #[test]
    fn initial_position() {
        let expected = [1, 9, 81, 658, 4265, 27117, 167140, 1049442, 6483961, 41022423];
        for (depth, &n) in expected.iter().enumerate() {
            assert_eq!(perft(&Position::START, depth as u32), n, "depth {depth}");
        }
    }
}
