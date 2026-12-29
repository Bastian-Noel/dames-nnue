//! Position representation.

use crate::bitboard::{BLACK_START, BOARD, FIRST_RANK, LAST_RANK, WHITE_START, turned};
use crate::moves::Move;

/// Quiet king plies after which the game is drawn: 25 moves by each side.
pub const DRAW_PLIES: u32 = 50;
/// Plies of an ending against a lone king with three pieces: 16 moves each.
pub const THREE_PLIES: u32 = 32;
/// The same with two pieces or one: 5 moves each.
pub const TWO_PLIES: u32 = 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Color {
    White = 0,
    Black = 1,
}

impl Color {
    #[inline(always)]
    pub const fn flip(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

/// The side to move as a type, so the hot code is compiled once per colour
/// and never branches on it.
pub trait Side: Copy + 'static {
    type Opp: Side<Opp = Self>;
    const COLOR: Color;
    const WHITE: bool;
    /// The rank where this side's men become kings.
    const PROMOTION: u64;
}

#[derive(Clone, Copy, Debug)]
pub struct White;
#[derive(Clone, Copy, Debug)]
pub struct Black;

impl Side for White {
    type Opp = Black;
    const COLOR: Color = Color::White;
    const WHITE: bool = true;
    const PROMOTION: u64 = LAST_RANK;
}

impl Side for Black {
    type Opp = White;
    const COLOR: Color = Color::Black;
    const WHITE: bool = false;
    const PROMOTION: u64 = FIRST_RANK;
}

/// The pieces, without the side to move.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(C)]
pub struct Board {
    pub white: u64,
    pub black: u64,
    /// Kings of both colours.
    pub kings: u64,
}

impl Board {
    pub const START: Board = Board { white: WHITE_START, black: BLACK_START, kings: 0 };
    pub const EMPTY: Board = Board { white: 0, black: 0, kings: 0 };

    #[inline(always)]
    pub fn own<S: Side>(&self) -> u64 {
        if S::WHITE { self.white } else { self.black }
    }

    #[inline(always)]
    pub fn enemy<S: Side>(&self) -> u64 {
        if S::WHITE { self.black } else { self.white }
    }

    #[inline(always)]
    pub fn occupied(&self) -> u64 {
        self.white | self.black
    }

    #[inline(always)]
    pub fn piece_count(&self) -> u32 {
        self.occupied().count_ones()
    }

    /// The board turned by 180 degrees with colours swapped: the same game
    /// seen by the other player.
    #[inline(always)]
    pub fn flipped(&self) -> Board {
        Board { white: turned(self.black), black: turned(self.white), kings: turned(self.kings) }
    }

    /// Plays a move generated for `S` on this board.
    #[inline(always)]
    #[must_use]
    pub fn make<S: Side>(&self, m: Move) -> Board {
        let from = m.from_bit();
        let to = m.to_bit();
        let keep = !m.captured();
        let own = self.own::<S>() ^ from ^ to;
        let enemy = self.enemy::<S>() & keep;
        let kings = (self.kings & keep & !from) | (m.king_after() << m.to());
        if S::WHITE { Board { white: own, black: enemy, kings } } else { Board { white: enemy, black: own, kings } }
    }

    /// How many plies an ending with this material may last, or 0 if there is
    /// no such limit: a lone king against at most three pieces, one of them a
    /// king.
    #[inline(always)]
    pub fn ending(&self) -> u32 {
        let count = self.piece_count();
        if count > 4 { 0 } else { self.ending_of(count) }
    }

    #[inline(never)]
    fn ending_of(&self, count: u32) -> u32 {
        let lone = |a: u64, b: u64| a.count_ones() == 1 && a & self.kings != 0 && b & self.kings != 0;
        if !(lone(self.white, self.black) || lone(self.black, self.white)) {
            0
        } else if count == 4 {
            THREE_PLIES
        } else {
            TWO_PLIES
        }
    }

    /// Well-formed: only squares of the board, no square holds two pieces, no
    /// man stands on its promotion rank, at most 20 pieces a side.
    pub fn is_valid(&self) -> bool {
        self.occupied() & !BOARD == 0
            && self.white & self.black == 0
            && self.kings & !(self.white | self.black) == 0
            && self.white & !self.kings & LAST_RANK == 0
            && self.black & !self.kings & FIRST_RANK == 0
            && self.white.count_ones() <= 20
            && self.black.count_ones() <= 20
    }
}

/// A complete game position: what FEN describes plus the draw counters.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Position {
    pub board: Board,
    pub side: Color,
    /// Consecutive plies in which only kings moved and nothing was captured.
    pub quiet_plies: u32,
    /// Plies played in an ending with a limit (`Board::ending`), since the
    /// last capture or promotion.
    pub ending_plies: u32,
}

impl Position {
    pub const START: Position = Position::new(Board::START, Color::White);

    pub const fn new(board: Board, side: Color) -> Position {
        Position { board, side, quiet_plies: 0, ending_plies: 0 }
    }

    #[must_use]
    pub fn make(&self, m: Move) -> Position {
        let board = match self.side {
            Color::White => self.board.make::<White>(m),
            Color::Black => self.board.make::<Black>(m),
        };
        let quiet_plies = if m.is_irreversible() { 0 } else { self.quiet_plies + 1 };
        let calm = !m.is_capture() && !m.is_promotion();
        let ending_plies = if calm && board.ending() != 0 { self.ending_plies + 1 } else { 0 };
        Position { board, side: self.side.flip(), quiet_plies, ending_plies }
    }

    /// Whether a counter has run out.
    pub fn expired(&self) -> bool {
        let limit = self.board.ending();
        self.quiet_plies >= DRAW_PLIES || limit != 0 && self.ending_plies >= limit
    }
}
