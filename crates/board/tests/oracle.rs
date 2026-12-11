//! Differential test against kzero's `board-game` Go implementation
//! (CGOS rules = Chinese: area scoring, no suicide, positional superko).

use board::{Color, Game, Move};
use board_game::board::{Board as _, Player};
use board_game::games::go::{GoBoard, Komi, Move as BgMove, Rules, Tile};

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
fn matches_board_game() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut plays = 0;
    for (size, games) in [
        (2, 500),
        (3, 500),
        (4, 300),
        (5, 200),
        (9, 100),
        (13, 30),
        (19, 20),
    ] {
        let area = size * size;
        for _ in 0..games {
            let mut ours = Game::new(size, 7.5);
            let mut bg = GoBoard::new(size as u8, Komi::new(15), Rules::cgos());
            let tile = |ours: &Game, p| {
                let (x, y) = ours.board().xy(p);
                Tile::new(x as u8, y as u8)
            };
            let mut moves = 0;
            loop {
                for p in ours.board().points() {
                    let expected = match bg.stone_at(tile(&ours, p)) {
                        None => Color::Empty,
                        Some(Player::A) => Color::Black,
                        Some(Player::B) => Color::White,
                    };
                    assert_eq!(
                        ours.board().color(p),
                        expected,
                        "stone at {:?}",
                        ours.board().xy(p)
                    );
                }
                if ours.is_over() {
                    assert!(bg.outcome().is_some());
                    let s = bg.current_score();
                    assert_eq!(ours.board().area().map(u32::from), [s.a, s.b], "area");
                    break;
                }
                let mut legal = vec![];
                for p in ours.board().points() {
                    let ok = ours.is_legal(Move::Play(p));
                    let bg_ok = bg.is_available_move(BgMove::Place(tile(&ours, p))).unwrap();
                    assert_eq!(ok, bg_ok, "legality at {:?}", ours.board().xy(p));
                    if ok {
                        legal.push(p);
                    }
                }
                let (mv, bg_mv) =
                    if legal.is_empty() || moves >= 3 * area || rng.below(2 * area) == 0 {
                        (Move::Pass, BgMove::Pass)
                    } else {
                        let p = legal[rng.below(legal.len())];
                        plays += 1;
                        (Move::Play(p), BgMove::Place(tile(&ours, p)))
                    };
                ours.play(mv).unwrap();
                bg.play(bg_mv).unwrap();
                moves += 1;
            }
        }
    }
    eprintln!("{plays} plays compared");
}
