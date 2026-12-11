use super::{assert_consistent, parse};
use crate::Board;
use crate::Color::{Black, Empty, White};

#[test]
fn single_capture() {
    let mut b = parse(
        ". X .
         X O X
         . . .",
    );
    let (l, w) = (b.loc(1, 2), b.loc(1, 1));
    assert_eq!(b.hash_after(l, Black), {
        let mut c = b;
        c.play(l, Black);
        c.hash()
    });
    assert_eq!(b.play(l, Black), 1);
    assert_eq!(b.color(w), Empty);
    assert_consistent(&b);
}

#[test]
fn multi_chain_capture() {
    let mut b = parse(
        ". X . X .
         X O . O X
         . X . X .
         . . . . .
         . . . . .",
    );
    let l = b.loc(2, 1);
    let h = b.hash_after(l, Black);
    assert_eq!(b.play(l, Black), 2);
    assert_eq!(b.hash(), h);
    assert_eq!(b.libs(l), 4);
    assert_consistent(&b);
}

#[test]
fn merge_counts_shared_libs_once() {
    let mut b = parse(
        "X . X . .
         . . . . .
         . . . . .
         . . . . .
         . . . . .",
    );
    let l = b.loc(1, 0);
    b.play(l, Black);
    assert_eq!(b.chain_len(l), 3);
    assert_eq!(b.libs(l), 4);
    assert_consistent(&b);
}

#[test]
fn suicide() {
    let b = parse(
        ". X .
         X . .
         . . .",
    );
    assert!(b.is_suicide(b.loc(0, 0), White));
    assert!(!b.is_suicide(b.loc(0, 0), Black));

    let b = parse(
        "O X .
         . X .
         X . .",
    );
    assert!(b.is_suicide(b.loc(0, 1), White), "multi-stone suicide");
}

#[test]
fn capture_is_not_suicide() {
    let b = parse(
        ". X O .
         X . X O
         . X O .
         . . . .",
    );
    assert!(!b.is_suicide(b.loc(1, 1), White));
}

#[test]
fn area_scoring() {
    let b = parse(
        ". X O .
         . X O .
         . X O .
         . X O .",
    );
    assert_eq!(b.area(), [8, 8]);
    let b = parse(
        "X . O
         X . O
         X . O",
    );
    assert_eq!(b.area(), [3, 3], "shared region is neutral");
    assert_eq!(Board::new(9).area(), [0, 0]);
}
