//! The numbers of the search that only matches can settle.
//!
//! Each is an option of the protocol, `setoption name NAME value N`. They are
//! not meant for players.

macro_rules! params {
    ($($(#[$doc:meta])* $name:ident: $default:literal, $min:literal..=$max:literal;)*) => {
        #[derive(Clone, Debug)]
        pub struct Params { $($(#[$doc])* pub $name: i32,)* }

        impl Default for Params {
            fn default() -> Params {
                Params { $($name: $default,)* }
            }
        }

        impl Params {
            /// Name, default, smallest and largest value.
            pub const LIST: &[(&str, i32, i32, i32)] = &[$((stringify!($name), $default, $min, $max),)*];

            /// False when there is no such parameter or the value is out of
            /// its range.
            pub fn set(&mut self, name: &str, value: i32) -> bool {
                match name {
                    $(stringify!($name) if ($min..=$max).contains(&value) => self.$name = value,)*
                    _ => return false,
                }
                true
            }
        }
    };
}

params! {
    /// Half the width of the first window around the last score.
    aspiration: 10, 1..=100;
    /// From this depth on, a node without a table move is searched a ply less
    /// deep.
    iir_depth: 4, 2..=64;
    /// A node is cut off when the estimate exceeds beta by this much for every
    /// ply of depth.
    rfp_margin: 35, 0..=200;
    /// The last moves are skipped when the estimate is this far below alpha:
    /// a constant and a part for every ply of depth.
    futility_base: 40, 0..=300;
    futility_slope: 60, 0..=300;
    /// ProbCut is tried from this depth on, with this margin: a constant and a
    /// part for every ply of depth.
    probcut_depth: 8, 4..=64;
    probcut_base: 12, 0..=200;
    probcut_slope: 4, 0..=40;
    /// Singular moves are looked for from this depth on. They have to be this
    /// much better for every 16 plies of depth.
    singular_depth: 6, 4..=64;
    singular_margin: 16, 0..=200;
    /// Late moves are reduced by base + slope * ln(depth) * ln(number), all in
    /// 1024ths of a ply.
    lmr_base: 614, -2048..=4096;
    lmr_slope: 465, 0..=2000;
    /// Less in nodes of the principal variation.
    lmr_pv: 1024, 0..=4096;
    /// Less for 1024 points of history.
    lmr_history: 256, 0..=2048;
    /// What a cut-off adds to the history of its move: this times the square of
    /// the depth, up to the maximum.
    history_slope: 8, 1..=64;
    history_max: 1200, 100..=8000;
}
