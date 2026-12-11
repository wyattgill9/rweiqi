//! Go board under Chinese rules.
//!
//! [`Board`] layout follows KataGo (`cpp/game/board.cpp`): a wall-padded
//! array, chains as circular linked lists, exact liberty counts kept at each
//! chain head. Turn order, superko and scoring live in [`Game`].

mod game;

pub use game::{Game, Illegal, Move};

pub const MAX_SIZE: usize = 19;
const ARR: usize = (MAX_SIZE + 1) * (MAX_SIZE + 2) + 1;

/// Index into the padded board: `(x+1) + (y+1)*(size+1)`.
pub type Loc = u16;

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Color {
    Empty = 0,
    Black = 1,
    White = 2,
    Wall = 3,
}

use Color::{Black, Empty, Wall, White};

impl Color {
    pub fn opp(self) -> Color {
        match self {
            Black => White,
            White => Black,
            c => c,
        }
    }
}

// ponytail: u64 hash; move to u128 if hash collisions ever show up in search tables.
static ZOBRIST: [[u64; 2]; ARR] = {
    let mut t = [[0; 2]; ARR];
    let mut s: u64 = 0;
    let mut i = 0;
    while i < ARR {
        let mut j = 0;
        while j < 2 {
            // splitmix64
            s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            t[i][j] = z ^ (z >> 31);
            j += 1;
        }
        i += 1;
    }
    t
};

fn zobrist(loc: usize, c: Color) -> u64 {
    ZOBRIST[loc][c as usize - 1]
}

#[derive(Clone, Copy)]
pub struct Board {
    size: usize,
    color: [Color; ARR],
    /// Chain head of each stone. Stale for empty points.
    head: [Loc; ARR],
    /// Next stone in the chain, circular.
    next: [Loc; ARR],
    /// Liberty count, valid at chain heads.
    libs: [u16; ARR],
    /// Stone count, valid at chain heads.
    len: [u16; ARR],
    hash: u64,
}

impl Board {
    pub fn new(size: usize) -> Board {
        assert!(
            (1..=MAX_SIZE).contains(&size),
            "board size {size} not in 1..={MAX_SIZE}"
        );
        let mut b = Board {
            size,
            color: [Wall; ARR],
            head: [0; ARR],
            next: [0; ARR],
            libs: [0; ARR],
            len: [0; ARR],
            hash: 0,
        };
        for p in b.points() {
            b.color[p as usize] = Empty;
        }
        b
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn loc(&self, x: usize, y: usize) -> Loc {
        debug_assert!(x < self.size && y < self.size);
        ((x + 1) + (y + 1) * (self.size + 1)) as Loc
    }

    pub fn xy(&self, loc: Loc) -> (usize, usize) {
        let s = self.size + 1;
        (loc as usize % s - 1, loc as usize / s - 1)
    }

    /// All on-board points, row by row.
    pub fn points(&self) -> impl Iterator<Item = Loc> + use<> {
        let s = self.size;
        (0..s * s).map(move |i| ((i % s + 1) + (i / s + 1) * (s + 1)) as Loc)
    }

    pub fn color(&self, loc: Loc) -> Color {
        self.color[loc as usize]
    }

    /// Liberties of the chain at `loc`, which must hold a stone.
    pub fn libs(&self, loc: Loc) -> u16 {
        self.libs[self.head[loc as usize] as usize]
    }

    /// Stones in the chain at `loc`, which must hold a stone.
    pub fn chain_len(&self, loc: Loc) -> u16 {
        self.len[self.head[loc as usize] as usize]
    }

    /// Zobrist hash of the stones (not the player to move).
    pub fn hash(&self) -> u64 {
        self.hash
    }

    fn adj(&self, loc: usize) -> [usize; 4] {
        let s = self.size + 1;
        [loc - 1, loc + 1, loc - s, loc + s]
    }

    /// Would `c` playing at empty `loc` leave its own chain without liberties?
    pub fn is_suicide(&self, loc: Loc, c: Color) -> bool {
        let o = c.opp();
        !self.adj(loc as usize).into_iter().any(|a| {
            let ac = self.color[a];
            ac == Empty
                || (ac == c && self.libs(a as Loc) > 1)
                || (ac == o && self.libs(a as Loc) == 1)
        })
    }

    /// Hash after `c` plays at empty `loc`, captures resolved. Not valid for suicide.
    pub fn hash_after(&self, loc: Loc, c: Color) -> u64 {
        let o = c.opp();
        let mut h = self.hash ^ zobrist(loc as usize, c);
        let mut seen = [0; 4];
        let mut n = 0;
        for a in self.adj(loc as usize) {
            if self.color[a] == o && self.libs(a as Loc) == 1 {
                let head = self.head[a];
                if seen[..n].contains(&head) {
                    continue;
                }
                seen[n] = head;
                n += 1;
                let mut cur = a;
                loop {
                    h ^= zobrist(cur, o);
                    cur = self.next[cur] as usize;
                    if cur == a {
                        break;
                    }
                }
            }
        }
        h
    }

    /// Play `c` at `loc`, which must be empty and not suicide. Returns stones captured.
    pub fn play(&mut self, loc: Loc, c: Color) -> u16 {
        debug_assert!(matches!(c, Black | White));
        debug_assert_eq!(self.color(loc), Empty);
        debug_assert!(!self.is_suicide(loc, c));
        let o = c.opp();
        let l = loc as usize;
        let adj = self.adj(l);

        self.color[l] = c;
        self.hash ^= zobrist(l, c);
        self.head[l] = loc;
        self.next[l] = loc;
        self.len[l] = 1;
        self.libs[l] = adj.iter().filter(|&&a| self.color[a] == Empty).count() as u16;

        let mut captured = 0;
        let mut opp_seen = [0; 4];
        let mut n = 0;
        for a in adj {
            if self.color[a] == c {
                if self.head[a] == self.head[l] {
                    continue;
                }
                // `loc` was one of its liberties.
                self.libs[self.head[a] as usize] -= 1;
                self.merge(a, l);
            } else if self.color[a] == o {
                let head = self.head[a];
                if opp_seen[..n].contains(&head) {
                    continue;
                }
                opp_seen[n] = head;
                n += 1;
                self.libs[head as usize] -= 1;
                if self.libs[head as usize] == 0 {
                    captured += self.remove_chain(a);
                }
            }
        }
        captured
    }

    /// Is empty `loc` adjacent to the chain headed at `head`?
    fn is_lib_of(&self, loc: usize, head: usize) -> bool {
        self.adj(loc)
            .into_iter()
            .any(|a| self.color[a] == self.color[head] && self.head[a] as usize == head)
    }

    /// Relabel the smaller chain into the larger, counting its new liberties.
    fn merge(&mut self, a: usize, b: usize) {
        let (mut h1, mut h2) = (self.head[a] as usize, self.head[b] as usize);
        if self.len[h1] < self.len[h2] {
            std::mem::swap(&mut h1, &mut h2);
        }
        self.len[h1] += self.len[h2];
        let mut new_libs = 0;
        let mut cur = h2;
        loop {
            // Relabelling as we go also dedups liberties shared within chain 2.
            for n in self.adj(cur) {
                if self.color[n] == Empty && !self.is_lib_of(n, h1) {
                    new_libs += 1;
                }
            }
            self.head[cur] = h1 as Loc;
            let nx = self.next[cur] as usize;
            if nx == h2 {
                break;
            }
            cur = nx;
        }
        self.libs[h1] += new_libs;
        // h1 -> h2 -> ... -> last2 -> (old next of h1) -> ... -> h1
        self.next[cur] = self.next[h1];
        self.next[h1] = h2 as Loc;
    }

    fn remove_chain(&mut self, loc: usize) -> u16 {
        let c = self.color[loc];
        let mut n = 0;
        let mut cur = loc;
        loop {
            self.hash ^= zobrist(cur, c);
            self.color[cur] = Empty;
            n += 1;
            self.add_libs(cur, c.opp());
            cur = self.next[cur] as usize;
            if cur == loc {
                break;
            }
        }
        n
    }

    /// Give one liberty to each distinct `c` chain next to `loc`.
    fn add_libs(&mut self, loc: usize, c: Color) {
        let mut seen = [0; 4];
        let mut n = 0;
        for a in self.adj(loc) {
            if self.color[a] == c {
                let head = self.head[a];
                if !seen[..n].contains(&head) {
                    seen[n] = head;
                    n += 1;
                    self.libs[head as usize] += 1;
                }
            }
        }
    }

    /// Area per colour, `[black, white]`: stones plus empty regions bordered by only that colour.
    pub fn area(&self) -> [u16; 2] {
        let mut area = [0; 2];
        let mut visited = [false; ARR];
        let mut stack = [0; ARR];
        for p in self.points() {
            let p = p as usize;
            match self.color[p] {
                Black => area[0] += 1,
                White => area[1] += 1,
                Empty if !visited[p] => {
                    visited[p] = true;
                    stack[0] = p;
                    let (mut sp, mut region, mut border) = (1, 0, 0u8);
                    while sp > 0 {
                        sp -= 1;
                        region += 1;
                        for a in self.adj(stack[sp]) {
                            match self.color[a] {
                                Empty if !visited[a] => {
                                    visited[a] = true;
                                    stack[sp] = a;
                                    sp += 1;
                                }
                                Black | White => border |= self.color[a] as u8,
                                _ => {}
                            }
                        }
                    }
                    match border {
                        1 => area[0] += region,
                        2 => area[1] += region,
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        area
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Rebuild chains, liberties and hash from `color` alone.
    pub(crate) fn rebuild(b: &Board) -> Board {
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

    pub(crate) fn assert_consistent(b: &Board) {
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
    pub(crate) fn parse(s: &str) -> Board {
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
}
