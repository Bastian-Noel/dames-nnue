//! `Sums` are a block of accumulators that is being worked on, `Total` is the
//! sum of `clamp(a, 0, QA)^2`, which fits 16 bits, times their weights.

/// Accumulators or weights are stored in blocks of this many values.
pub const BLOCK: usize = 64;

#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub struct Block(pub [i16; BLOCK]);

cfg_select! {
    all(target_arch = "x86_64", target_feature = "avx2") => { pub use avx2::{Sums, Total}; }
    all(target_arch = "wasm32", target_feature = "simd128") => { pub use wasm::{Sums, Total}; }
    _ => { pub use portable::{Sums, Total}; }
}

#[cfg_attr(all(target_arch = "x86_64", target_feature = "avx2"), allow(dead_code))]
#[cfg_attr(all(target_arch = "wasm32", target_feature = "simd128"), allow(dead_code))]
pub mod portable {
    use super::{BLOCK, Block};
    use crate::eval::nnue::QA;

    pub struct Sums([i16; BLOCK]);

    impl Sums {
        #[inline(always)]
        pub fn load(from: &Block) -> Sums {
            Sums(from.0)
        }
        #[inline(always)]
        pub fn add(&mut self, added: &Block) {
            self.0.iter_mut().zip(&added.0).for_each(|(s, a)| *s = s.wrapping_add(*a));
        }
        #[inline(always)]
        pub fn subtract(&mut self, removed: &Block) {
            self.0.iter_mut().zip(&removed.0).for_each(|(s, r)| *s = s.wrapping_sub(*r));
        }
        #[inline(always)]
        pub fn store(&self, to: &mut Block) {
            to.0 = self.0;
        }
    }

    pub struct Total(i32);

    impl Total {
        #[inline(always)]
        pub fn new() -> Total {
            Total(0)
        }
        #[inline(always)]
        pub fn add(&mut self, sums: &Sums, weights: &Block) {
            for (&a, &w) in sums.0.iter().zip(&weights.0) {
                let a = a.clamp(0, QA as i16);
                self.0 += (a * a) as i32 * w as i32;
            }
        }
        #[inline(always)]
        pub fn sum(self) -> i32 {
            self.0
        }
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
mod wasm {
    use super::{BLOCK, Block};
    use crate::eval::nnue::QA;
    use core::arch::wasm32::*;

    const VECTORS: usize = BLOCK / 8;

    #[inline(always)]
    fn vector(block: &Block, i: usize) -> v128 {
        assert!(i < VECTORS);
        // SAFETY: the vector is inside the block.
        unsafe { v128_load(block.0.as_ptr().cast::<v128>().add(i)) }
    }

    pub struct Sums([v128; VECTORS]);

    impl Sums {
        #[inline(always)]
        pub fn load(from: &Block) -> Sums {
            Sums(core::array::from_fn(|i| vector(from, i)))
        }
        #[inline(always)]
        pub fn add(&mut self, added: &Block) {
            self.0.iter_mut().enumerate().for_each(|(i, s)| *s = i16x8_add(*s, vector(added, i)));
        }
        #[inline(always)]
        pub fn subtract(&mut self, removed: &Block) {
            self.0.iter_mut().enumerate().for_each(|(i, s)| *s = i16x8_sub(*s, vector(removed, i)));
        }
        #[inline(always)]
        pub fn store(&self, to: &mut Block) {
            for (i, s) in self.0.iter().enumerate() {
                // SAFETY: as for `vector`.
                unsafe { v128_store(to.0.as_mut_ptr().cast::<v128>().add(i), *s) };
            }
        }
    }

    pub struct Total(v128);

    impl Total {
        #[inline(always)]
        pub fn new() -> Total {
            Total(i32x4_splat(0))
        }
        #[inline(always)]
        pub fn add(&mut self, sums: &Sums, weights: &Block) {
            for (i, &a) in sums.0.iter().enumerate() {
                let a = i16x8_min(i16x8_max(a, i16x8_splat(0)), i16x8_splat(QA as i16));
                self.0 = i32x4_add(self.0, i32x4_dot_i16x8(i16x8_mul(a, a), vector(weights, i)));
            }
        }
        #[inline(always)]
        pub fn sum(self) -> i32 {
            i32x4_extract_lane::<0>(self.0)
                + i32x4_extract_lane::<1>(self.0)
                + i32x4_extract_lane::<2>(self.0)
                + i32x4_extract_lane::<3>(self.0)
        }
    }
}

#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
mod avx2 {
    use super::{BLOCK, Block};
    use crate::eval::nnue::QA;
    use core::arch::x86_64::*;

    const VECTORS: usize = BLOCK / 16;

    #[inline(always)]
    fn vectors(block: &Block) -> [__m256i; VECTORS] {
        // SAFETY: AVX2 is statically enabled, the vectors are all inside the
        // block, and blocks are aligned to 64 bytes.
        core::array::from_fn(|i| unsafe { _mm256_load_si256(block.0.as_ptr().cast::<__m256i>().add(i)) })
    }

    pub struct Sums([__m256i; VECTORS]);

    impl Sums {
        #[inline(always)]
        pub fn load(from: &Block) -> Sums {
            Sums(vectors(from))
        }
        #[inline(always)]
        pub fn add(&mut self, added: &Block) {
            for (s, a) in self.0.iter_mut().zip(vectors(added)) {
                // SAFETY: AVX2 is statically enabled.
                *s = unsafe { _mm256_add_epi16(*s, a) };
            }
        }
        #[inline(always)]
        pub fn subtract(&mut self, removed: &Block) {
            for (s, r) in self.0.iter_mut().zip(vectors(removed)) {
                // SAFETY: AVX2 is statically enabled.
                *s = unsafe { _mm256_sub_epi16(*s, r) };
            }
        }
        #[inline(always)]
        pub fn store(&self, to: &mut Block) {
            for (i, s) in self.0.iter().enumerate() {
                // SAFETY: as for `vectors`.
                unsafe { _mm256_store_si256(to.0.as_mut_ptr().cast::<__m256i>().add(i), *s) };
            }
        }
    }

    /// One sum for each vector of a block, as a single chain of additions would
    /// take longer than everything else.
    pub struct Total([__m256i; VECTORS]);

    impl Total {
        #[inline(always)]
        pub fn new() -> Total {
            // SAFETY: AVX2 is statically enabled.
            Total([unsafe { _mm256_setzero_si256() }; VECTORS])
        }
        #[inline(always)]
        pub fn add(&mut self, sums: &Sums, weights: &Block) {
            for ((total, a), w) in self.0.iter_mut().zip(sums.0).zip(vectors(weights)) {
                // SAFETY: AVX2 is statically enabled.
                *total = unsafe {
                    let a = _mm256_min_epi16(_mm256_max_epi16(a, _mm256_setzero_si256()), _mm256_set1_epi16(QA as i16));
                    _mm256_add_epi32(*total, _mm256_madd_epi16(_mm256_mullo_epi16(a, a), w))
                };
            }
        }
        #[inline(always)]
        pub fn sum(self) -> i32 {
            let [a, b, c, d] = self.0;
            // SAFETY: AVX2 is statically enabled.
            unsafe {
                let x = _mm256_add_epi32(_mm256_add_epi32(a, b), _mm256_add_epi32(c, d));
                let x = _mm_add_epi32(_mm256_castsi256_si128(x), _mm256_extracti128_si256::<1>(x));
                let x = _mm_add_epi32(x, _mm_shuffle_epi32::<0b01_00_11_10>(x));
                let x = _mm_add_epi32(x, _mm_shuffle_epi32::<0b10_11_00_01>(x));
                _mm_cvtsi128_si32(x)
            }
        }
    }
}
