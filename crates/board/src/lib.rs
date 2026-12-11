//! Go under Chinese rules: [`Board`] holds the stones, [`Game`] adds turn
//! order, positional superko and area scoring.

mod board;
mod game;
#[cfg(test)]
mod tests;

pub use board::{Board, Color, Loc, MAX_SIZE};
pub use game::{Game, Illegal, Move};
