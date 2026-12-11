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
                (loc as usize) < crate::ARR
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Color::{Black, White};
    use crate::tests::{assert_consistent, parse};

    #[test]
    fn simple_ko() {
        let b = parse(
            ". X O .
             X . X O
             . X O .
             . . . .",
        );
        let (take, retake) = (b.loc(1, 1), b.loc(2, 1));
        let mut g = Game::from_position(b, White, 7.5);
        g.play(Move::Play(take)).unwrap();
        assert_eq!(g.board().color(retake), Color::Empty);
        assert!(!g.is_legal(Move::Play(retake)), "immediate retake");
        assert_eq!(g.play(Move::Play(retake)), Err(Illegal));
        // Ko threat and answer elsewhere, then the retake is fine.
        g.play(Move::Play(b.loc(3, 3))).unwrap();
        g.play(Move::Play(b.loc(0, 3))).unwrap();
        assert!(g.is_legal(Move::Play(retake)));
    }

    #[test]
    fn positional_superko() {
        // 2x2 cycle where the repeat captures three stones, so simple ko misses it.
        let mut g = Game::new(2, 0.0);
        let at = |x, y| g.board().loc(x, y);
        let (a, b, c, d) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
        for mv in [a, d, b, c, a, b] {
            g.play(Move::Play(mv)).unwrap();
        }
        assert_eq!(g.to_move(), Black);
        assert!(!g.board().is_suicide(a, Black));
        assert!(
            !g.is_legal(Move::Play(a)),
            "would recreate the lone black stone at a"
        );
    }

    #[test]
    fn passes_end_game() {
        let mut g = Game::new(5, 7.5);
        g.play(Move::Pass).unwrap();
        g.play(Move::Play(g.board().loc(2, 2))).unwrap();
        g.play(Move::Pass).unwrap();
        assert!(!g.is_over());
        g.play(Move::Pass).unwrap();
        assert!(g.is_over());
        assert_eq!(g.legal_moves().count(), 0);
        // Black passed first, so the lone stone (and the whole board) is White's.
        assert_eq!(g.score(), -25.0 - 7.5);
    }

    struct Rng(u64);
    impl Rng {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % n as u64) as usize
        }
    }

    #[test]
    fn random_games_stay_consistent() {
        let mut rng = Rng(0x2545_F491_4F6C_DD1D);
        let (mut captures, mut plays) = (0, 0);
        for (size, games) in [(2, 50), (3, 50), (5, 30), (9, 20), (19, 5)] {
            for _ in 0..games {
                let mut g = Game::new(size, 7.5);
                let mut moves = 0;
                while !g.is_over() && moves < 3 * size * size {
                    let legal: Vec<Move> = g.legal_moves().collect();
                    let mv = if rng.below(2 * size * size) == 0 {
                        Move::Pass
                    } else {
                        legal[rng.below(legal.len())]
                    };
                    let before = *g.board();
                    g.play(mv).unwrap();
                    if let Move::Play(loc) = mv {
                        assert_eq!(g.board().hash(), before.hash_after(loc, g.to_move().opp()));
                        plays += 1;
                        let after = g
                            .board()
                            .points()
                            .filter(|&p| g.board().color(p) != Color::Empty)
                            .count();
                        let prev = before
                            .points()
                            .filter(|&p| before.color(p) != Color::Empty)
                            .count();
                        captures += (after <= prev) as u32;
                    }
                    assert_consistent(g.board());
                    moves += 1;
                }
            }
        }
        eprintln!("{plays} plays, {captures} captures");
        assert!(captures > 100, "random games should exercise captures");
    }
}
