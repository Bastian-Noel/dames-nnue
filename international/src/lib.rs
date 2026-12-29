//! An international draughts engine: the search and the network of `shashki`
//! carried over to the board of 100 squares.

pub mod bitboard;
pub mod board;
pub mod engine;
pub mod eval;
pub mod game;
mod hash;
pub mod movegen;
pub mod moves;
pub mod notation;
pub mod params;
pub mod perft;
pub mod score;
mod search;
mod tt;

pub use board::{Board, Color, Position};
pub use engine::{Engine, Info, Limits, Options};
pub use eval::nnue::{Network, NetworkError};
pub use moves::Move;
pub use notation::ParseError;
