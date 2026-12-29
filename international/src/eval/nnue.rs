//! Neural network evaluation, for a network trained elsewhere and loaded from
//! a file (`EvalFile`). Without one the engine uses [`super::hce`].
//!
//! ```text
//! 200 inputs x 2 views -> width accumulators x 2 -> clipped square -> 1 of BUCKETS outputs
//! ```
//!
//! An input is a (piece kind, square) pair seen by one player: own men, own
//! kings, enemy men, enemy kings. The other player's view is the same network
//! on the board turned by 180 degrees, so one weight matrix serves both. The
//! view of the side to move always comes first in the output layer. The output
//! weights are chosen by the number of pieces.
//!
//! The accumulators are sums of weight columns. The cache keeps every
//! accumulator *together with the board it belongs to* and computes the
//! difference from the boards. Nothing has to be undone and nothing can become
//! stale.

use super::simd::{BLOCK, Block, Sums, Total};
use crate::bitboard::{WIDTH, sparse};
use crate::board::{Board, Side};
use crate::eval::Evaluator;
use crate::score::{EVAL_LIMIT, MAX_PLY};
use std::io;
use std::path::Path;
use std::sync::Arc;

pub const INPUTS: usize = 200;
pub const MAX_WIDTH: usize = 1024;
pub const BUCKETS: usize = 8;

/// Accumulator value that stands for an activation of 1: the largest whose
/// square fits 16 bits.
pub const QA: i32 = 181;
/// Scale of the output weights.
pub const QB: i32 = 128;
/// Evaluation points per unit of network output.
pub const SCALE: i32 = 200;

/// More pieces than this never stand on a board.
const MAX_FEATURES: usize = 40;
/// Bound on hidden weights: no accumulator can leave 16 bits (see `validate`).
pub const HIDDEN_WEIGHT_LIMIT: i32 = 799;
/// Bound on output weights: `QA * weight` fits 16 bits.
pub const OUTPUT_WEIGHT_LIMIT: i32 = 181;

/// Which output weights a position uses.
#[inline(always)]
pub const fn bucket(pieces: u32) -> usize {
    let b = pieces.saturating_sub(1) as usize / 5;
    if b < BUCKETS { b } else { BUCKETS - 1 }
}

/// Columns in memory: one for every bit of the four boards, those that are no
/// square among them.
const COLUMNS: usize = 256;

/// Quantised weights. A "column" is one value per accumulator, `blocks` long.
pub struct Network {
    blocks: usize,
    /// `COLUMNS` columns.
    columns: Box<[Block]>,
    /// One column.
    bias: Box<[Block]>,
    /// Two columns, own view first, for each of the `BUCKETS`.
    output: Box<[Block]>,
    output_bias: [i32; BUCKETS],
}

impl core::fmt::Debug for Network {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Network").field("width", &self.width()).finish_non_exhaustive()
    }
}

/// A network file is a 64-byte header and the weights, all little-endian: the
/// magic, then `INPUTS`, the width and `BUCKETS` as `u32`, zeros up to 64
/// bytes; `i16` weights of the input columns (scale `QA`), `i16` hidden biases
/// (`QA`), `i16` output weights by bucket and view (`QB`), and 16 `i32` output
/// biases (`QA * QB`, the first `BUCKETS` are used). Input `50 * kind + square`
/// has the kinds own men, own kings, enemy men, enemy kings and the squares
/// counted from the player's side, `bitboard::dense`.
const MAGIC: [u8; 8] = *b"D10N0001";
const HEADER: usize = 64;

const fn file_size(width: usize) -> usize {
    HEADER + (INPUTS + 1 + 2 * BUCKETS) * width * size_of::<i16>() + 16 * size_of::<i32>()
}

/// Why bytes are not a usable network.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum NetworkError {
    /// The header or the size is wrong.
    Format,
    /// A weight is beyond `HIDDEN_WEIGHT_LIMIT` or `OUTPUT_WEIGHT_LIMIT`.
    Weights,
    /// The weights allow outputs that do not fit 32 bits.
    Overflow,
}

impl core::fmt::Display for NetworkError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            NetworkError::Format => "not a network file for this program",
            NetworkError::Weights => "network weights out of range",
            NetworkError::Overflow => "network output could overflow",
        })
    }
}

impl core::error::Error for NetworkError {}

impl Network {
    /// Reads a network file. One with bad contents is an error of the kind
    /// `InvalidData`.
    pub fn load(path: impl AsRef<Path>) -> io::Result<Network> {
        let path = path.as_ref();
        std::fs::read(path)
            .and_then(|bytes| Network::from_bytes(&bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)))
            .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))
    }

    /// Number of accumulators of one view.
    pub fn width(&self) -> usize {
        self.blocks * BLOCK
    }

    /// Reads the contents of a network file.
    pub fn from_bytes(bytes: &[u8]) -> Result<Network, NetworkError> {
        let word = |at: usize| bytes.get(at..at + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        let width = word(12).unwrap_or(0) as usize;
        if !bytes.starts_with(&MAGIC)
            || word(8) != Some(INPUTS as i32)
            || word(16) != Some(BUCKETS as i32)
            || !(BLOCK..=MAX_WIDTH).contains(&width)
            || !width.is_multiple_of(BLOCK)
            || bytes.len() != file_size(width)
        {
            return Err(NetworkError::Format);
        }
        let blocks = width / BLOCK;
        let column = width * size_of::<i16>();
        let (inputs, rest) = bytes[HEADER..].split_at(INPUTS * column);
        let (bias, rest) = rest.split_at(column);
        let (output, biases) = rest.split_at(2 * BUCKETS * column);
        let shorts = |bytes: &[u8]| -> Vec<Block> {
            bytes.as_chunks().0.as_chunks().0.iter().map(|b: &[[u8; 2]; BLOCK]| Block(b.map(i16::from_le_bytes))).collect()
        };
        let mut columns = vec![Block([0; BLOCK]); COLUMNS * blocks];
        for (i, column) in shorts(inputs).chunks_exact(blocks).enumerate() {
            let place = i / 50 * 64 + sparse(i as u32 % 50) as usize;
            columns[place * blocks..][..blocks].copy_from_slice(column);
        }
        let network = Network {
            blocks,
            columns: columns.into(),
            bias: shorts(bias).into(),
            output: shorts(output).into(),
            output_bias: core::array::from_fn(|i| i32::from_le_bytes(biases.as_chunks().0[i])),
        };
        network.validate()?;
        Ok(network)
    }

    /// Rejects weights that could overflow.
    ///
    /// An accumulator is the bias and at most 40 columns, updated in wrapping
    /// 16-bit arithmetic, so only its final value has to fit.
    fn validate(&self) -> Result<(), NetworkError> {
        const { assert!((MAX_FEATURES as i32 + 1) * HIDDEN_WEIGHT_LIMIT <= i16::MAX as i32) };
        let exceeds = |blocks: &[Block], limit: i32| {
            blocks.iter().any(|b| b.0.iter().fold(false, |any, w| any | (w.unsigned_abs() as i32 > limit)))
        };
        if exceeds(&self.columns, HIDDEN_WEIGHT_LIMIT)
            || exceeds(&self.bias, HIDDEN_WEIGHT_LIMIT)
            || exceeds(&self.output, OUTPUT_WEIGHT_LIMIT)
        {
            return Err(NetworkError::Weights);
        }
        for (pair, bias) in self.output.chunks_exact(2 * self.blocks).zip(&self.output_bias) {
            let size: u32 = pair.iter().map(|b| b.0.iter().map(|w| w.unsigned_abs() as u32).sum::<u32>()).sum();
            let largest = size as i64 * (QA * QA) as i64;
            // The bias is added after a division by QA.
            if largest > i32::MAX as i64 || largest / QA as i64 + (*bias as i64).abs() > i32::MAX as i64 {
                return Err(NetworkError::Overflow);
            }
        }
        Ok(())
    }
}

/// A set of inputs as in White's view: men and kings of White, then of Black.
/// The number of an input is that of the board times 64 and the bit.
type Inputs = [u64; 4];

#[inline(always)]
fn inputs(b: &Board) -> Inputs {
    [b.white & !b.kings, b.white & b.kings, b.black & !b.kings, b.black & b.kings]
}

/// The number that the same piece has in Black's view: colours swapped, board
/// turned.
#[inline(always)]
const fn turned(input: usize) -> usize {
    // 53 - bit is (bit ^ 63) - 10.
    (input ^ (128 | 63)) - (64 - WIDTH as usize)
}

/// Slot of ply 0. The two before it stay empty: they stand for a start from
/// nothing, and spare the first plies a special case.
const FIRST: usize = 2;

/// Evaluator state of one search thread.
pub struct Nnue {
    network: Arc<Network>,
    /// For every slot the column of White's view, then that of Black's.
    sums: Box<[Block]>,
    /// What `sums` are the sums of.
    boards: [Board; FIRST + MAX_PLY + 1],
}

impl core::fmt::Debug for Nnue {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Nnue").field("network", &self.network).finish_non_exhaustive()
    }
}

/// Some inputs in a list.
struct List {
    inputs: [u8; MAX_FEATURES],
    len: usize,
}

impl List {
    #[inline(always)]
    fn new(sets: Inputs) -> List {
        let mut list = List { inputs: [0; MAX_FEATURES], len: 0 };
        for (i, mut set) in sets.into_iter().enumerate() {
            while set != 0 {
                // A board has at most 40 pieces; the remainder spares a check.
                list.inputs[list.len % MAX_FEATURES] = (i * 64) as u8 | set.trailing_zeros() as u8;
                list.len += 1;
                set &= set - 1;
            }
        }
        list.len = list.len.min(MAX_FEATURES);
        list
    }
}

impl Nnue {
    pub fn new(network: Arc<Network>) -> Nnue {
        let boards = [Board::EMPTY; FIRST + MAX_PLY + 1];
        // Without inputs the sums are the bias.
        let sums = network.bias.repeat(2 * boards.len()).into_boxed_slice();
        Nnue { network, sums, boards }
    }

    /// The slot whose sums are the cheapest to turn into those for `new`: that
    /// of the parent, the sibling evaluated last, the grandparent or the empty
    /// board.
    #[inline(always)]
    fn nearest(&self, new: &Board, slot: usize) -> usize {
        const { assert!(FIRST + MAX_PLY < 256) };
        let key = |at: usize| {
            let old = &self.boards[at];
            ((old.white ^ new.white).count_ones() + (old.black ^ new.black).count_ones()) as usize * 256 + at
        };
        key(slot - 1).min(key(slot)).min(key(slot - 2)).min(key(0)) % 256
    }

    /// `first` is the view of the side to move: 0 for White, 1 for Black.
    #[inline(never)]
    fn value(&mut self, b: &Board, ply: usize, first: usize) -> i32 {
        let slot = FIRST + ply;
        let from = self.nearest(b, slot);
        let (new, old) = (inputs(b), inputs(&self.boards[from]));
        self.boards[slot] = *b;
        let bucket = bucket(b.piece_count());
        let added = List::new(core::array::from_fn(|i| new[i] & !old[i]));
        let removed = List::new(core::array::from_fn(|i| old[i] & !new[i]));
        // SAFETY: `from` and `slot` were just used as indices of slots, and the
        // constant is the number of blocks, or 0 if it is only known at run time.
        let sum = unsafe {
            match self.network.blocks {
                2 => self.change::<2>(from, slot, &added, &removed, bucket, first),
                4 => self.change::<4>(from, slot, &added, &removed, bucket, first),
                _ => self.change::<0>(from, slot, &added, &removed, bucket, first),
            }
        };
        // The activations carry QA^2, the weights QB.
        let sum = sum / QA + self.network.output_bias[bucket];
        ((sum as i64 * SCALE as i64 / (QA * QB) as i64) as i32).clamp(-EVAL_LIMIT, EVAL_LIMIT)
    }

    /// Adds the columns of `added` to the sums of slot `from`, takes off those
    /// of `removed`, stores the new sums in slot `to` and returns the output for
    /// them, all in one pass.
    ///
    /// # Safety
    /// `from` and `to` must be slots; they may be equal. `bucket` must be below
    /// `BUCKETS` and `first` 0 or 1.
    #[inline(always)]
    unsafe fn change<const BLOCKS: usize>(
        &mut self,
        from: usize,
        to: usize,
        added: &List,
        removed: &List,
        bucket: usize,
        first: usize,
    ) -> i32 {
        let network = &*self.network;
        let blocks = if BLOCKS > 0 { BLOCKS } else { network.blocks };
        let sums = self.sums.as_mut_ptr();
        // SAFETY: there are two columns of sums for every slot and two of
        // weights for every bucket.
        unsafe {
            let pass = Pass {
                source: sums.add(2 * from * blocks),
                target: sums.add(2 * to * blocks),
                columns: network.columns.as_ptr(),
                weights: network.output.as_ptr().add(2 * bucket * blocks),
                blocks,
                first,
            };
            let (a, r) = (&added.inputs, &removed.inputs);
            match (added.len, removed.len) {
                // A quiet move and captures: straight code.
                (1, 1) => pass.run(&[a[0]], &[r[0]]),
                (1, 2) => pass.run(&[a[0]], &[r[0], r[1]]),
                (1, 3) => pass.run(&[a[0]], &[r[0], r[1], r[2]]),
                (2, 2) => pass.run(&[a[0], a[1]], &[r[0], r[1]]),
                (2, 3) => pass.run(&[a[0], a[1]], &[r[0], r[1], r[2]]),
                (2, 4) => pass.run(&[a[0], a[1]], &[r[0], r[1], r[2], r[3]]),
                (a_len, r_len) => pass.run(&a[..a_len], &r[..r_len]),
            }
        }
    }
}

impl Evaluator for Nnue {
    #[inline(always)]
    fn evaluate<S: Side>(&mut self, b: &Board, ply: usize) -> i32 {
        self.value(b, ply, !S::WHITE as usize)
    }
}

/// Where the columns for a change are. Those of `source`, `target` and
/// `weights` are pairs: of the sums the one of White's view comes first, of the
/// weights the one for the side to move, which has the view `first`.
struct Pass {
    source: *const Block,
    target: *mut Block,
    columns: *const Block,
    weights: *const Block,
    blocks: usize,
    first: usize,
}

impl Pass {
    /// # Safety
    /// The pointers must be valid for `blocks` blocks, or twice as many for a
    /// pair, or all columns. The inputs must be bits of the board.
    #[inline(always)]
    unsafe fn run<A: AsRef<[u8]> + ?Sized, R: AsRef<[u8]> + ?Sized>(&self, added: &A, removed: &R) -> i32 {
        let mut total = Total::new();
        for view in 0..2 {
            let place = |&input: &u8| if view == 0 { input as usize } else { turned(input as usize) };
            for at in 0..self.blocks {
                // SAFETY: the caller vouches for the pointers, and `at` is
                // below `blocks`.
                unsafe {
                    let column = |input: &u8| &*self.columns.add(place(input) * self.blocks + at);
                    let mut sums = Sums::load(&*self.source.add(view * self.blocks + at));
                    for input in added.as_ref() {
                        sums.add(column(input));
                    }
                    for input in removed.as_ref() {
                        sums.subtract(column(input));
                    }
                    sums.store(&mut *self.target.add(view * self.blocks + at));
                    total.add(&sums, &*self.weights.add((view ^ self.first) * self.blocks + at));
                }
            }
        }
        total.sum()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::simd::portable;
    use super::*;
    use crate::bitboard::{BOARD, Bits, dense};
    use crate::board::{Black, Color, Position, White};

    fn random(state: &mut u64) -> u64 {
        *state = state.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
        *state >> 33
    }

    /// A network file with random weights.
    pub(crate) fn random_file(state: &mut u64, width: usize) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend([INPUTS, width, BUCKETS].iter().flat_map(|&n| (n as u32).to_le_bytes()));
        bytes.resize(HEADER, 0);
        let output = (170 * 128 / width as i32).min(170);
        for (count, limit) in [(INPUTS * width, 150), (width, 300), (2 * BUCKETS * width, output)] {
            for _ in 0..count {
                let w = random(state) as i32 % (2 * limit + 1) - limit;
                bytes.extend((w as i16).to_le_bytes());
            }
        }
        bytes.extend((0..16).flat_map(|i| (if i < BUCKETS { 100 * i as i32 - 200 } else { 0 }).to_le_bytes()));
        bytes
    }

    /// What the file says, computed from its bytes in the plainest way.
    fn plain(file: &[u8], width: usize, b: &Board) -> i32 {
        let short = |i: usize| i16::from_le_bytes([file[HEADER + 2 * i], file[HEADER + 2 * i + 1]]) as i32;
        let k = bucket(b.piece_count());
        let mut total = 0;
        for (view, board) in [*b, b.flipped()].iter().enumerate() {
            for unit in 0..width {
                let mut sum = short(INPUTS * width + unit);
                for (kind, set) in inputs(board).into_iter().enumerate() {
                    for bit in Bits(set) {
                        sum += short((50 * kind + dense(bit) as usize) * width + unit);
                    }
                }
                total += sum.clamp(0, QA).pow(2) * short((INPUTS + 1 + 2 * k + view) * width + unit);
            }
        }
        let at = file.len() - 64 + 4 * k;
        let bias = i32::from_le_bytes(file[at..at + 4].try_into().unwrap());
        (((total / QA + bias) as i64 * SCALE as i64 / (QA * QB) as i64) as i32).clamp(-EVAL_LIMIT, EVAL_LIMIT)
    }

    #[test]
    fn black_sees_the_board_turned() {
        for bit in Bits(BOARD) {
            for kind in 0..4 {
                let there = turned(kind * 64 + bit as usize);
                assert_eq!((there / 64, 1 << (there % 64)), (kind ^ 2, crate::bitboard::turned(1 << bit)));
            }
        }
    }

    /// Cached accumulators equal fresh ones and what the file says, whatever
    /// the order of plies.
    #[test]
    fn incremental_equals_fresh() {
        for width in [64, 128, 192, 256] {
            let mut state = 8;
            let file = random_file(&mut state, width);
            let network = Arc::new(Network::from_bytes(&file).unwrap());
            let mut nnue = Nnue::new(network.clone());
            let mut different = std::collections::HashSet::new();
            for _ in 0..40 {
                let (mut p, mut ply) = (Position::START, 0);
                loop {
                    let moves = p.legal_moves();
                    if moves.is_empty() || ply > 100 {
                        break;
                    }
                    p = p.make(moves[random(&mut state) as usize % moves.len()]);
                    ply += 1 + random(&mut state) as usize % 3 / 2;
                    if random(&mut state).is_multiple_of(3) {
                        continue;
                    }
                    let b = if p.side == Color::White { p.board } else { p.board.flipped() };
                    let cached = match p.side {
                        Color::White => nnue.evaluate::<White>(&p.board, ply),
                        Color::Black => nnue.evaluate::<Black>(&p.board, ply),
                    };
                    assert_eq!(cached, plain(&file, width, &b), "{p}");
                    different.insert(cached);
                }
            }
            assert!(different.len() > 100);
        }
    }

    #[test]
    fn vectors_equal_the_portable_code() {
        let mut state = 5;
        let mut block = |limit: i32| {
            Block(core::array::from_fn(|_| (random(&mut state) as i32 % (2 * limit + 1) - limit) as i16))
        };
        for _ in 0..1000 {
            let (a, b, c, w) = (block(3000), block(700), block(700), block(181));
            let (mut fast, mut slow) = (Sums::load(&a), portable::Sums::load(&a));
            (fast.add(&b), fast.subtract(&c), slow.add(&b), slow.subtract(&c));
            let (mut x, mut y) = (Total::new(), portable::Total::new());
            (x.add(&fast, &w), y.add(&slow, &w));
            assert_eq!(x.sum(), y.sum());
        }
    }

    #[test]
    fn damaged_files_are_rejected() {
        let good = random_file(&mut 5, 128);
        assert!(Network::from_bytes(&good).is_ok());
        assert!(Network::from_bytes(&good[..good.len() - 1]).is_err());
        let mut bad = good.clone();
        bad[0] ^= 1;
        assert!(Network::from_bytes(&bad).is_err());
        let mut large = good;
        large[HEADER..HEADER + 2].copy_from_slice(&i16::MAX.to_le_bytes());
        assert!(Network::from_bytes(&large).is_err());
    }
}
