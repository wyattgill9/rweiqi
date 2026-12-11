//! Unit tests; children of the crate root so they can check private chain data.

mod board;
mod game;

use crate::Color::{Black, Empty, White};
use crate::board::*;

/// Rebuild chains, liberties and hash from `color` alone.
fn rebuild(b: &Board) -> Board {
    let mut r = Board::new(b.size);
    r.color = b.color;
    let mut done = [false; ARR];
    for p in b.points() {
        let p = p as usize;
        let c = r.color[p];
        if done[p] || c == Empty {
            continue;
        }
        let mut stones = vec![p];
        done[p] = true;
        let mut i = 0;
        while i < stones.len() {
            for a in r.adj(stones[i]) {
                if r.color[a] == c && !done[a] {
                    done[a] = true;
                    stones.push(a);
                }
            }
            i += 1;
        }
        let mut libs: Vec<usize> = stones
            .iter()
            .flat_map(|&s| r.adj(s))
            .filter(|&a| r.color[a] == Empty)
            .collect();
        libs.sort();
        libs.dedup();
        for (k, &s) in stones.iter().enumerate() {
            r.head[s] = p as Loc;
            r.next[s] = stones[(k + 1) % stones.len()] as Loc;
            r.hash ^= zobrist(s, c);
        }
        r.libs[p] = libs.len() as u16;
        r.len[p] = stones.len() as u16;
    }
    r
}

fn assert_consistent(b: &Board) {
    let r = rebuild(b);
    assert_eq!(b.hash, r.hash, "hash");
    for p in b.points() {
        if b.color(p) == Empty {
            continue;
        }
        assert_eq!(b.libs(p), r.libs(p), "libs at {:?}", b.xy(p));
        assert_eq!(b.chain_len(p), r.chain_len(p), "len at {:?}", b.xy(p));
        // The `next` cycle from p is exactly p's chain.
        let (mut cur, mut n) = (p as usize, 0);
        loop {
            assert_eq!(b.head[cur], b.head[p as usize]);
            assert_eq!(r.head[cur], r.head[p as usize]);
            n += 1;
            cur = b.next[cur] as usize;
            if cur == p as usize {
                break;
            }
        }
        assert_eq!(n, b.chain_len(p));
    }
}

/// Board from rows of `X` (black), `O` (white), `.` (empty); first row is y = 0.
fn parse(s: &str) -> Board {
    let rows: Vec<Vec<char>> = s
        .lines()
        .map(|l| l.chars().filter(|c| !c.is_whitespace()).collect::<Vec<_>>())
        .filter(|r| !r.is_empty())
        .collect();
    let mut b = Board::new(rows.len());
    for (y, row) in rows.iter().enumerate() {
        assert_eq!(row.len(), rows.len(), "board must be square");
        for (x, ch) in row.iter().enumerate() {
            b.color[b.loc(x, y) as usize] = match ch {
                'X' => Black,
                'O' => White,
                _ => Empty,
            };
        }
    }
    rebuild(&b)
}
