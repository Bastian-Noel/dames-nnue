//! Text forms of positions and moves, with the official square numbers.
//!
//! `W:W31,32,K33:B1,K2` - side to move, then the pieces of each side, kings
//! marked with `K`. Optional further fields are the draw counters in plies:
//! quiet king moves, then the ending.

use crate::bitboard::{BOARD, Bits, STEPS, number, parse_square};
use crate::board::{Board, Color, Position};
use crate::movegen::legal_moves;
use crate::moves::{Move, MoveList};

/// Why a text is not a position, or not a move in one.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum ParseError {
    /// Not a position, for this reason.
    Position(String),
    /// Not the notation of a move.
    NotAMove(String),
    IllegalMove(String),
    /// Several legal moves fit. Naming more of the landing squares in between
    /// tells them apart.
    AmbiguousMove(String),
}

impl core::fmt::Display for ParseError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ParseError::Position(reason) => f.write_str(reason),
            ParseError::NotAMove(text) => write!(f, "not a move: {text}"),
            ParseError::IllegalMove(text) => write!(f, "illegal move: {text}"),
            ParseError::AmbiguousMove(text) => write!(f, "ambiguous move: {text}"),
        }
    }
}

impl core::error::Error for ParseError {}

impl core::str::FromStr for Position {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Position, ParseError> {
        let bad = |reason: String| ParseError::Position(reason);
        let text = text.trim().trim_end_matches('.');
        let mut fields = text.split(':');
        let side = match fields.next().map(str::trim) {
            Some("W" | "w") => Color::White,
            Some("B" | "b") => Color::Black,
            other => return Err(bad(format!("bad side to move: {other:?}"))),
        };
        let mut board = Board::EMPTY;
        let mut counters = Vec::new();
        for field in fields {
            let field = field.trim();
            let (white, list) = match field.as_bytes().first() {
                Some(b'W' | b'w') => (true, &field[1..]),
                Some(b'B' | b'b') => (false, &field[1..]),
                Some(c) if c.is_ascii_digit() => {
                    counters.push(field.parse().map_err(|_| bad(format!("bad draw counter: {field}")))?);
                    continue;
                }
                None => continue,
                _ => return Err(bad(format!("bad field: {field}"))),
            };
            for item in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let (king, name) = match item.strip_prefix(['K', 'k']) {
                    Some(rest) => (true, rest),
                    None => (false, item),
                };
                let sq = parse_square(name).ok_or_else(|| bad(format!("bad square: {item}")))?;
                let bit = 1 << sq;
                if board.occupied() & bit != 0 {
                    return Err(bad(format!("square used twice: {item}")));
                }
                if white {
                    board.white |= bit
                } else {
                    board.black |= bit
                }
                if king {
                    board.kings |= bit;
                }
            }
        }
        if !board.is_valid() {
            return Err(bad("a man on its promotion rank, or more than 20 pieces a side".into()));
        }
        let mut p = Position::new(board, side);
        p.quiet_plies = counters.first().copied().unwrap_or(0);
        p.ending_plies = counters.get(1).copied().unwrap_or(0);
        Ok(p)
    }
}

impl core::fmt::Display for Position {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let list = |pieces: u64| {
            let mut squares: Vec<u32> = Bits(pieces).collect();
            squares.reverse();
            let names: Vec<String> = squares
                .into_iter()
                .map(|s| format!("{}{}", if self.board.kings >> s & 1 != 0 { "K" } else { "" }, number(s)))
                .collect();
            names.join(",")
        };
        let side = if self.side == Color::White { 'W' } else { 'B' };
        write!(f, "{side}:W{}:B{}", list(self.board.white), list(self.board.black))?;
        if self.quiet_plies != 0 || self.ending_plies != 0 {
            write!(f, ":{}:{}", self.quiet_plies, self.ending_plies)?;
        }
        Ok(())
    }
}

impl Board {
    /// The board as text, White at the bottom: `o`/`O` white man/king, `x`/`X`
    /// black.
    pub fn diagram(&self) -> String {
        let mut out = String::new();
        for n in 1..=50 {
            let bit = 1u64 << parse_square(&n.to_string()).expect("a square");
            let row = (n - 1) / 5;
            if (n - 1) % 5 == 0 && row % 2 == 0 {
                out.push_str("  ");
            }
            let king = self.kings & bit != 0;
            out.push_str(match (self.white & bit != 0, self.black & bit != 0) {
                (true, _) if king => "O   ",
                (true, _) => "o   ",
                (_, true) if king => "X   ",
                (_, true) => "x   ",
                _ => ".   ",
            });
            if n % 5 == 0 {
                out.push_str(&format!("  {n}\n"));
            }
        }
        out
    }
}

/// The next square in a direction.
fn neighbour(sq: u32, dir: usize) -> Option<u32> {
    let to = if dir < 2 { sq + STEPS[dir] } else { sq.checked_sub(STEPS[dir])? };
    (to < 64 && BOARD >> to & 1 != 0).then_some(to)
}

/// Visits every way to play `m` as a list of landing squares until `visit`
/// returns true; returns whether it did.
fn any_path(b: &Board, m: Move, visit: &mut dyn FnMut(&[u32]) -> bool) -> bool {
    struct Walk<'a> {
        occupied: u64,
        king: bool,
        to: u32,
        path: Vec<u32>,
        visit: &'a mut dyn FnMut(&[u32]) -> bool,
    }
    impl Walk<'_> {
        fn go(&mut self, at: u32, left: u64) -> bool {
            if left == 0 {
                return at == self.to && (self.visit)(&self.path);
            }
            for dir in 0..4 {
                let mut over = neighbour(at, dir);
                while let Some(sq) = over
                    && self.king
                    && self.occupied >> sq & 1 == 0
                {
                    over = neighbour(sq, dir);
                }
                let Some(over) = over.filter(|&sq| left >> sq & 1 != 0) else { continue };
                let mut land = neighbour(over, dir);
                while let Some(sq) = land
                    && self.occupied >> sq & 1 == 0
                {
                    self.path.push(sq);
                    let found = self.go(sq, left & !(1 << over));
                    self.path.pop();
                    if found {
                        return true;
                    }
                    if !self.king {
                        break;
                    }
                    land = neighbour(sq, dir);
                }
            }
            false
        }
    }
    if !m.is_capture() {
        return visit(&[m.to()]);
    }
    let king = b.kings & m.from_bit() != 0;
    let mut walk = Walk { occupied: b.occupied() & !m.from_bit(), king, to: m.to(), path: Vec::new(), visit };
    walk.go(m.from(), m.captured())
}

impl Position {
    /// Legal moves as a list.
    pub fn legal_moves(&self) -> Vec<Move> {
        let mut list = MoveList::new();
        legal_moves(self, &mut list);
        list.to_vec()
    }

    /// The text of a legal move: `32-28`, or `28x19x10` with every landing
    /// square of a capture.
    pub fn move_text(&self, m: Move) -> String {
        let separator = if m.is_capture() { 'x' } else { '-' };
        let mut text = number(m.from()).to_string();
        any_path(&self.board, m, &mut |path| {
            for &sq in path {
                text.push(separator);
                text.push_str(&number(sq).to_string());
            }
            true
        });
        text
    }

    /// Finds the legal move a text describes. Landing squares in between may
    /// be left out as long as the move stays unambiguous. `Move::exact` is
    /// understood too.
    pub fn parse_move(&self, text: &str) -> Result<Move, ParseError> {
        if text.contains('/') {
            return self.legal_moves().into_iter().find(|m| m.exact() == text).ok_or(ParseError::IllegalMove(text.into()));
        }
        let squares: Option<Vec<u32>> = text.split(['-', 'x', ':']).map(parse_square).collect();
        let Some([from, steps @ ..]) = squares.as_deref().filter(|s| s.len() >= 2) else {
            return Err(ParseError::NotAMove(text.into()));
        };
        let find = |accept: &dyn Fn(&[u32]) -> bool| -> Vec<Move> {
            let mut moves = self.legal_moves();
            moves.retain(|m| m.from() == *from && any_path(&self.board, *m, &mut |p| accept(p)));
            moves
        };
        // A complete path names one move; only then may squares be missing.
        let mut matching = find(&|path| path == steps);
        if matching.is_empty() {
            matching = find(&|path| {
                let mut rest = path.iter();
                path.last() == steps.last() && steps.iter().all(|sq| rest.any(|s| s == sq))
            });
        }
        match matching[..] {
            [m] => Ok(m),
            [] => Err(ParseError::IllegalMove(text.into())),
            _ => Err(ParseError::AmbiguousMove(text.into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moves(fen: &str) -> Vec<String> {
        let p: Position = fen.parse().unwrap();
        let mut texts: Vec<String> = p.legal_moves().into_iter().map(|m| p.move_text(m)).collect();
        texts.sort();
        texts
    }

    #[test]
    fn positions_and_moves_round_trip() {
        let mut p = Position::START;
        assert_eq!(moves(&p.to_string()), ["31-26", "31-27", "32-27", "32-28", "33-28", "33-29", "34-29", "34-30", "35-30"]);
        let mut seed = 1u64;
        for _ in 0..20_000 {
            assert_eq!(p.to_string().parse::<Position>().unwrap(), p);
            let list = p.legal_moves();
            if list.is_empty() || p.expired() {
                p = Position::START;
                continue;
            }
            for &m in &list {
                assert_eq!(p.parse_move(&p.move_text(m)), Ok(m), "{p} {m:?}");
                assert_eq!(p.parse_move(&m.exact()), Ok(m), "{p} {m:?}");
            }
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            p = p.make(list[(seed >> 33) as usize % list.len()]);
        }
    }

    #[test]
    fn rules_of_capture() {
        // Two pieces rather than one.
        assert_eq!(moves("W:W37,42:B31,32,22"), ["37x28x17"]);
        // Backward too.
        assert_eq!(moves("W:W27:B32"), ["27x38"]);
        // A man that only passes the last rank stays a man.
        let p: Position = "W:W12:B8,9".parse().unwrap();
        let m = p.legal_moves()[0];
        assert_eq!((p.move_text(m).as_str(), m.king_after()), ("12x3x14", 0));
        // One that ends there is crowned.
        let p: Position = "W:W12:B8".parse().unwrap();
        assert_eq!(p.legal_moves()[0].king_after(), 1);
        // A king chooses where it lands, but cannot jump two pieces in a row.
        assert_eq!(moves("W:WK46:B28"), ["46x10", "46x14", "46x19", "46x23", "46x5"]);
        assert_eq!(moves("W:WK46:B23,28"), ["46-32", "46-37", "46-41"]);
    }

    /// The endings against a lone king, and the king moves without capture.
    #[test]
    fn counters() {
        let play = |fen: &str, line: &[&str]| {
            line.iter().fold(fen.parse::<Position>().unwrap(), |p, m| p.make(p.parse_move(m).unwrap()))
        };
        let p = play("W:WK50,K49:BK1", &["50-45", "1-6", "49-44"]);
        assert_eq!((p.quiet_plies, p.ending_plies, p.board.ending()), (3, 3, 10));
        let p = play("W:WK50,K49,48:BK1", &["48-42", "1-6"]);
        assert_eq!((p.quiet_plies, p.ending_plies, p.board.ending()), (1, 2, 32));
        assert_eq!("W:W50,49,48:BK1".parse::<Position>().unwrap().board.ending(), 0);
        assert_eq!("W:WK50,K49,48:BK1,K2".parse::<Position>().unwrap().board.ending(), 0);
    }
}
