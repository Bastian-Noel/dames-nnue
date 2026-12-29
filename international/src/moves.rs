//! Packed moves and the fixed-size list the generator fills.

use crate::bitboard::{compress, expand, number};
use core::mem::MaybeUninit;

/// A move in 64 bits:
///
/// ```text
/// bits  0..50  captured pieces, without the bits between the squares
/// bits 50..56  origin bit
/// bits 56..62  destination bit
/// bit  62      the piece is a king after the move
/// bit  63      irreversible: a capture or a move by a man
/// ```
///
/// The outcome of a move is fully determined by it: two capture paths that
/// take the same pieces and end on the same square are the same move.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Move(pub u64);

const FROM: u32 = 50;
const TO: u32 = 56;
const KING_AFTER: u32 = 62;
const IRREVERSIBLE: u32 = 63;
const CAPTURED: u64 = (1 << FROM) - 1;

impl Move {
    pub const NONE: Move = Move(0);

    #[inline(always)]
    pub const fn new(from: u32, to: u32, captured: u64, king_after: bool, irreversible: bool) -> Move {
        Move(
            compress(captured)
                | (from as u64) << FROM
                | (to as u64) << TO
                | (king_after as u64) << KING_AFTER
                | (irreversible as u64) << IRREVERSIBLE,
        )
    }

    #[inline(always)]
    pub const fn from(self) -> u32 {
        (self.0 >> FROM) as u32 & 63
    }
    #[inline(always)]
    pub const fn to(self) -> u32 {
        (self.0 >> TO) as u32 & 63
    }
    #[inline(always)]
    pub const fn from_bit(self) -> u64 {
        1u64.wrapping_shl((self.0 >> FROM) as u32)
    }
    #[inline(always)]
    pub const fn to_bit(self) -> u64 {
        1u64.wrapping_shl((self.0 >> TO) as u32)
    }
    #[inline(always)]
    pub const fn captured(self) -> u64 {
        expand(self.0)
    }
    /// The number of pieces taken.
    #[inline(always)]
    pub const fn taken(self) -> u32 {
        (self.0 & CAPTURED).count_ones()
    }
    /// 1 when the piece is a king after the move.
    #[inline(always)]
    pub const fn king_after(self) -> u64 {
        self.0 >> KING_AFTER & 1
    }
    #[inline(always)]
    pub const fn is_irreversible(self) -> bool {
        self.0 >> IRREVERSIBLE != 0
    }
    #[inline(always)]
    pub const fn is_capture(self) -> bool {
        self.0 & CAPTURED != 0
    }
    /// A quiet move by a man that becomes a king.
    #[inline(always)]
    pub const fn is_promotion(self) -> bool {
        self.0 >> KING_AFTER == 3 && !self.is_capture()
    }
    /// Origin and destination as one index below 4096, for history tables.
    #[inline(always)]
    pub const fn from_to(self) -> usize {
        (self.0 >> FROM) as usize & 4095
    }
}

impl Move {
    /// `32-28`, or `28x19/14,23` with the squares of the captured pieces: it
    /// names one move without a look at the board. For talk between programs.
    pub fn exact(self) -> String {
        let mut text = self.to_string();
        let mut taken: Vec<u32> = crate::bitboard::Bits(self.captured()).map(number).collect();
        taken.sort();
        for (i, n) in taken.into_iter().enumerate() {
            text.push(if i == 0 { '/' } else { ',' });
            text.push_str(&n.to_string());
        }
        text
    }
}

/// `32-28` or `28x19`; capture moves show only both ends.
impl core::fmt::Display for Move {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let sep = if self.is_capture() { 'x' } else { '-' };
        write!(f, "{}{sep}{}", number(self.from()), number(self.to()))
    }
}

impl core::fmt::Debug for Move {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self}({:x} k{})", self.captured(), self.king_after())
    }
}

/// Capacity of a move list. No position of a game comes near it; what does not
/// fit is left out.
pub const MAX_MOVES: usize = 256;

pub struct MoveList {
    len: usize,
    moves: [MaybeUninit<Move>; MAX_MOVES],
}

impl Default for MoveList {
    fn default() -> Self {
        Self::new()
    }
}

impl MoveList {
    #[inline(always)]
    pub const fn new() -> MoveList {
        MoveList { len: 0, moves: [MaybeUninit::uninit(); MAX_MOVES] }
    }

    #[inline(always)]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    #[inline(always)]
    pub fn push(&mut self, m: Move) {
        if self.len < MAX_MOVES {
            self.moves[self.len].write(m);
            self.len += 1;
        }
    }
}

impl core::fmt::Debug for MoveList {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl core::ops::Deref for MoveList {
    type Target = [Move];
    #[inline(always)]
    fn deref(&self) -> &[Move] {
        // SAFETY: `push` initialised the first `len` slots.
        unsafe { self.moves.get_unchecked(..self.len).assume_init_ref() }
    }
}
