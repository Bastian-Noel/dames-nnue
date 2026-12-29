//! Position hashing.
//!
//! It is cheaper to mix the whole position than to maintain a Zobrist key
//! through multi-piece captures.

use crate::board::{Board, Side};

const K0: u64 = 0x9E37_79B9_7F4A_7C15;
const K1: u64 = 0xD6E8_FEB8_6659_FD93;
const K2: u64 = 0xA076_1D64_78BD_642F;

/// The two halves of the product, low and high.
#[inline(always)]
const fn product(a: u64, b: u64) -> (u64, u64) {
    cfg_select! {
        target_arch = "wasm32" => {
            const LOW: u64 = u32::MAX as u64;
            let low = (a & LOW) * (b & LOW);
            let cross = (a >> 32) * (b & LOW) + (low >> 32);
            let other = (a & LOW) * (b >> 32) + (cross & LOW);
            (a.wrapping_mul(b), (a >> 32) * (b >> 32) + (cross >> 32) + (other >> 32))
        }
        _ => {
            let p = a as u128 * b as u128;
            (p as u64, (p >> 64) as u64)
        }
    }
}

/// `hash * len / 2^64`: spreads the hashes over `0..len`.
#[inline(always)]
pub const fn scale(hash: u64, len: usize) -> usize {
    product(hash, len as u64).1 as usize
}

#[inline(always)]
const fn fold(a: u64, b: u64) -> u64 {
    let (low, high) = product(a, b);
    low ^ high
}

#[inline(always)]
pub fn hash<S: Side>(b: &Board) -> u64 {
    // The boards leave the upper ten bits free.
    let kings = b.kings | (S::COLOR as u64) << 60;
    let mixed = fold(b.white ^ K0, b.black ^ K1);
    fold(mixed ^ b.white, kings ^ K2) ^ mixed.rotate_left(32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Black, Position, White};
    use std::collections::HashMap;

    /// Boards of random games have different hashes, in the bits of the key
    /// and in those that choose the place.
    #[test]
    fn few_collisions() {
        let mut seen: HashMap<Board, u64> = HashMap::new();
        let (mut p, mut seed) = (Position::START, 1u64);
        while seen.len() < 300_000 {
            seen.insert(p.board, hash::<White>(&p.board));
            assert_ne!(hash::<White>(&p.board), hash::<Black>(&p.board));
            let moves = p.legal_moves();
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            p = if moves.is_empty() || p.expired() { Position::START } else { p.make(moves[(seed >> 33) as usize % moves.len()]) };
        }
        for shift in [0, 32] {
            let different: std::collections::HashSet<u32> = seen.values().map(|h| (h >> shift) as u32).collect();
            // About n^2 / 2^33 = 10 are expected to coincide.
            assert!(seen.len() - different.len() < 40, "{}", seen.len() - different.len());
        }
    }
}
