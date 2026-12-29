//! Board geometry on 64-bit bitboards.
//!
//! The 50 dark squares take 54 bits: after every two ranks one bit stands for
//! no square. A diagonal step is then the same shift for every square, and one
//! that leaves the board lands on such a bit or beyond the last rank:
//!
//! ```text
//!   up-right = left 5       up-left = left 6    (seen by White, who moves up)
//!   down-left = right 5     down-right = right 6
//! ```
//!
//! Bit 0 is square 50 of the official numbers, the last bit is square 1, so
//! White begins on the low bits. Turning the board by 180 degrees reverses the
//! 54 bits.

/// Number of bits of the layout.
pub const WIDTH: u32 = 54;
/// The bits that are squares.
pub const BOARD: u64 = ((1 << WIDTH) - 1) & !(1 << 10 | 1 << 21 | 1 << 32 | 1 << 43);

/// Bit of a square counted 0 to 49 from White's side.
pub const fn sparse(dense: u32) -> u32 {
    dense + dense / 10
}

/// The other way round. Only for bits that are squares.
#[inline(always)]
pub const fn dense(bit: u32) -> u32 {
    bit - bit / 11
}

const fn rank_mask(rank: u32) -> u64 {
    let mut m = 0;
    let mut i = 0;
    while i < 5 {
        m |= 1 << sparse(5 * rank + i);
        i += 1;
    }
    m
}

/// The ranks from White's side.
pub const RANKS: [u64; 10] = {
    let mut r = [0; 10];
    let mut i = 0;
    while i < 10 {
        r[i] = rank_mask(i as u32);
        i += 1;
    }
    r
};
pub const FIRST_RANK: u64 = RANKS[0];
pub const LAST_RANK: u64 = RANKS[9];
pub const WHITE_START: u64 = RANKS[0] | RANKS[1] | RANKS[2] | RANKS[3];
pub const BLACK_START: u64 = RANKS[6] | RANKS[7] | RANKS[8] | RANKS[9];

/// Directions. `d & 1` is the line the direction runs along, `d ^ 2` its
/// opposite: 0 and 1 go up, 2 and 3 go down.
pub const STEPS: [u32; 4] = [5, 6, 5, 6];

/// One step in a direction; off the board it gives a bit outside of `BOARD`.
#[inline(always)]
pub const fn step(b: u64, dir: usize) -> u64 {
    if dir < 2 { b << STEPS[dir] } else { b >> STEPS[dir] }
}

/// All squares strictly beyond a square in a direction.
pub static RAY: [[u64; 64]; 4] = {
    let mut rays = [[0; 64]; 4];
    let mut dir = 0;
    while dir < 4 {
        let mut s = 0;
        while s < WIDTH {
            let mut t = step(1 << s & BOARD, dir) & BOARD;
            while t != 0 {
                rays[dir][s as usize] |= t;
                t = step(t, dir) & BOARD;
            }
            s += 1;
        }
        dir += 1;
    }
    rays
};

/// The long diagonal, squares 5 to 46.
pub const MAIN_ROAD: u64 = {
    let mut road = 1 << sparse(4);
    let mut t = road;
    while t != 0 {
        t = step(t, 0) & BOARD;
        road |= t;
    }
    road
};

/// The board turned by 180 degrees.
#[inline(always)]
pub const fn turned(b: u64) -> u64 {
    b.reverse_bits() >> (64 - WIDTH)
}

/// The 50 squares without the bits between them.
#[inline(always)]
pub const fn compress(b: u64) -> u64 {
    const TEN: u64 = 0x3FF;
    b & TEN | b >> 1 & TEN << 10 | b >> 2 & TEN << 20 | b >> 3 & TEN << 30 | b >> 4 & TEN << 40
}

/// The other way round. Bits from 50 on are ignored.
#[inline(always)]
pub const fn expand(b: u64) -> u64 {
    const TEN: u64 = 0x3FF;
    b & TEN | (b & TEN << 10) << 1 | (b & TEN << 20) << 2 | (b & TEN << 30) << 3 | (b & TEN << 40) << 4
}

/// Iterates over the set bits of a bitboard, lowest index first.
#[derive(Clone, Copy, Debug)]
pub struct Bits(pub u64);

impl Iterator for Bits {
    type Item = u32;
    #[inline(always)]
    fn next(&mut self) -> Option<u32> {
        if self.0 == 0 {
            return None;
        }
        let s = self.0.trailing_zeros();
        self.0 &= self.0 - 1;
        Some(s)
    }
}

/// The official number of a square, 1 to 50.
pub const fn number(bit: u32) -> u32 {
    50 - dense(bit)
}

/// The bit of an official number; `None` for anything else.
pub fn parse_square(name: &str) -> Option<u32> {
    let n: u32 = name.parse().ok()?;
    (1..=50).contains(&n).then(|| sparse(50 - n))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// File and rank from White's side, a dark square at the left end of odd ranks.
    fn place(bit: u32) -> (i32, i32) {
        let d = dense(bit) as i32;
        let rank = d / 5;
        // Square 46 is a1. Counted from the right: 50 is i1.
        (8 - 2 * (d % 5) + rank % 2, rank)
    }

    #[test]
    fn steps_are_diagonal() {
        let square = |file: i32, rank: i32| {
            Bits(BOARD).find(|&s| place(s) == (file, rank)).map_or(0, |s| 1u64 << s)
        };
        for s in Bits(BOARD) {
            let (f, r) = place(s);
            assert!((0..10).contains(&f) && (0..10).contains(&r) && (f + r) % 2 == 0);
            for (dir, (df, dr)) in [(1, 1), (-1, 1), (-1, -1), (1, -1)].into_iter().enumerate() {
                assert_eq!(step(1 << s, dir) & BOARD, square(f + df, r + dr), "{} {dir}", number(s));
            }
        }
    }

    #[test]
    fn turning_and_packing() {
        assert_eq!(BOARD.count_ones(), 50);
        assert_eq!(turned(WHITE_START), BLACK_START);
        assert_eq!(turned(BOARD), BOARD);
        assert_eq!(turned(MAIN_ROAD), MAIN_ROAD);
        assert_eq!(MAIN_ROAD.count_ones(), 10);
        assert!(MAIN_ROAD >> parse_square("46").unwrap() & 1 == 1 && MAIN_ROAD >> parse_square("5").unwrap() & 1 == 1);
        assert_eq!(compress(BOARD), (1 << 50) - 1);
        for s in Bits(BOARD) {
            assert_eq!(compress(1 << s), 1 << dense(s));
            assert_eq!(expand(compress(1 << s)), 1 << s);
            assert_eq!(turned(1 << s), 1 << parse_square(&(51 - number(s)).to_string()).unwrap());
            assert_eq!(parse_square(&number(s).to_string()), Some(s));
        }
    }
}
