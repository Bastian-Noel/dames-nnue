//! Rules of the other countries, on small positions where they part.
#![cfg(any(feature = "bresil", feature = "espagne", feature = "angleterre", feature = "italie"))]

use shashki::board::Position;
use shashki::perft::perft;

/// Counts that a separate implementation of the rules gives too.
#[test]
fn the_first_plies() {
    let counts: &[u64] = if cfg!(feature = "bresil") {
        &[7, 49, 302, 1469, 7473, 37628, 187302, 907830]
    } else if cfg!(feature = "angleterre") {
        &[7, 49, 302, 1469, 7361, 36768, 179740, 845931]
    } else {
        &[7, 49, 302, 1469, 7361, 36473, 177532, 828783]
    };
    for (depth, &count) in (1..).zip(counts) {
        assert_eq!(perft(&Position::START, depth), count, "depth {depth}");
    }
}

fn moves(fen: &str) -> Vec<String> {
    let p: Position = fen.parse().unwrap();
    let mut texts: Vec<_> = p.legal_moves().iter().map(|&m| p.move_text(m)).collect();
    texts.sort();
    texts
}

/// Two pieces rather than one, except in England, where the choice is free.
#[test]
fn the_largest_capture() {
    let both = moves("W:Wa1,e1:Bb2,d4,f2");
    if cfg!(feature = "angleterre") {
        assert_eq!(both, ["a1:c3:e5", "e1:g3"]);
    } else {
        assert_eq!(both, ["a1:c3:e5"]);
    }
}

/// A man takes backwards in Brazil only.
#[test]
fn men_and_backward_captures() {
    let takes = moves("W:We5:Bd4").iter().any(|m| m.contains(':'));
    assert_eq!(takes, cfg!(feature = "bresil"));
}

/// Kings fly in Brazil and Spain.
#[test]
fn kings() {
    let flying = cfg!(any(feature = "bresil", feature = "espagne"));
    assert_eq!(moves("W:WKa1:Bh2").len(), if flying { 7 } else { 1 });
}

/// In Italy a man may not take a king.
#[test]
fn a_man_against_a_king() {
    let takes = moves("W:Wc3:BKd4").iter().any(|m| m.contains(':'));
    assert_eq!(takes, !cfg!(feature = "italie"));
}
