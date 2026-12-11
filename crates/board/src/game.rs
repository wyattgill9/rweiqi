use std::collections::HashSet;

use crate::{Board, Color, Loc};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Move {
    Pass,
    Play(Loc),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Illegal;

/// A game under Chinese rules: area scoring, no suicide, positional superko,
/// two passes end the game. Games are played out; there is no dead-stone removal.
#[derive(Clone)]
pub struct Game {
    board: Board,
    to_move: Color,
    komi: f32,
    passes: u8,
    // ponytail: SipHash set, swap for a no-hash hasher if profiling flags it.
    seen: HashSet<u64>,
}

impl Game {
    pub fn new(size: usize, komi: f32) -> Game {
        Game::from_position(Board::new(size), Color::Black, komi)
    }

    /// Start from an arbitrary position; it becomes the first entry in the superko history.
    pub fn from_position(board: Board, to_move: Color, komi: f32) -> Game {
        assert!(matches!(to_move, Color::Black | Color::White));
        Game {
            seen: HashSet::from([board.hash()]),
            board,
            to_move,
            komi,
            passes: 0,
        }
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn to_move(&self) -> Color {
        self.to_move
    }

    pub fn komi(&self) -> f32 {
        self.komi
    }

    pub fn is_over(&self) -> bool {
        self.passes >= 2
    }

    pub fn is_legal(&self, mv: Move) -> bool {
        if self.is_over() {
            return false;
        }
        match mv {
            Move::Pass => true,
            Move::Play(loc) => {
                let b = &self.board;
                let c = self.to_move;
                (loc as usize) < crate::board::ARR
                    && b.color(loc) == Color::Empty
                    && !b.is_suicide(loc, c)
                    && !self.seen.contains(&b.hash_after(loc, c))
            }
        }
    }

    pub fn play(&mut self, mv: Move) -> Result<(), Illegal> {
        if !self.is_legal(mv) {
            return Err(Illegal);
        }
        match mv {
            Move::Pass => self.passes += 1,
            Move::Play(loc) => {
                self.board.play(loc, self.to_move);
                self.seen.insert(self.board.hash());
                self.passes = 0;
            }
        }
        self.to_move = self.to_move.opp();
        Ok(())
    }

    /// Every legal move, pass last.
    pub fn legal_moves(&self) -> impl Iterator<Item = Move> + '_ {
        self.board
            .points()
            .map(Move::Play)
            .chain([Move::Pass])
            .filter(|&mv| self.is_legal(mv))
    }

    /// Black area minus white area minus komi; positive means black wins.
    pub fn score(&self) -> f32 {
        let [b, w] = self.board.area();
        b as f32 - w as f32 - self.komi
    }
}
