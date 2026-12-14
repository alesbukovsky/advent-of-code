// puzzle: https://adventofcode.com/2026/day/9

use std::{ collections::{ HashSet, VecDeque }, env, fs, time::Instant };

use strum::{ EnumIter, IntoEnumIterator };

fn elapsed(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0  // milliseconds
}

fn read_data(path: &str) -> Vec<Vec<char>> {
    let raw = fs::read_to_string(path).unwrap_or_else(|err| panic!("cannot read {path}: {err}"));

    raw.lines().filter(|l| !l.is_empty()).map(|l| l.chars().collect()).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, EnumIter)]
pub enum Side {
    Up,
    Down,
    Left,
    Right,
}

// The solution is primarily based on edges, not tiles. This way, there is only three 
// states to deal with (wire, no wire and unknown), compared to eight tile states.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge { 
    Unknown, 
    Wire, 
    Empty 
}

// The puzzle description calls the '#' tile an "obstruction". It comes up 
// in the code often enough to justify the shorter name "wall" instead.

#[derive(Clone, Copy, Debug, PartialEq, EnumIter)]
pub enum Tile {
    Wall,
    Vertical,
    Horizontal,
    DownRight,
    DownLeft,
    UpRight,
    UpLeft,
    Unknown,
}

impl Tile {
    fn from_char(ch: char) -> Result<Tile, char> {
        match ch {
            '#' => Ok(Tile::Wall),
            '|' => Ok(Tile::Vertical),
            '-' => Ok(Tile::Horizontal),
            'F' => Ok(Tile::DownRight),
            '7' => Ok(Tile::DownLeft),
            'L' => Ok(Tile::UpRight),
            'J' => Ok(Tile::UpLeft),
            '.' => Ok(Tile::Unknown),
            _ => Err(ch),
        }
    }

    // edge of each side of a tile as (up, down, left, right)
    fn edges(self) -> (Edge, Edge, Edge, Edge) {
        match self {
            Tile::Wall => (Edge::Empty, Edge::Empty, Edge::Empty, Edge::Empty),
            Tile::Vertical => (Edge::Wire, Edge::Wire, Edge::Empty, Edge::Empty),
            Tile::Horizontal => (Edge::Empty, Edge::Empty, Edge::Wire, Edge::Wire),
            Tile::DownRight => (Edge::Empty, Edge::Wire, Edge::Empty, Edge::Wire),
            Tile::DownLeft => (Edge::Empty, Edge::Wire, Edge::Wire, Edge::Empty),
            Tile::UpRight => (Edge::Wire, Edge::Empty, Edge::Empty, Edge::Wire),
            Tile::UpLeft => (Edge::Wire, Edge::Empty, Edge::Wire, Edge::Empty),
            Tile::Unknown => (Edge::Unknown, Edge::Unknown, Edge::Unknown, Edge::Unknown),
        }
    }
}

// printing cost of a tile in microseconds
fn cost(tile: Tile) -> Option<u32> {
    match tile {
        Tile::Vertical => Some(2),
        Tile::Horizontal => Some(3),
        Tile::DownRight => Some(5),
        Tile::DownLeft => Some(7),
        Tile::UpRight => Some(11),
        Tile::UpLeft => Some(13),
        Tile::Wall | Tile::Unknown => None,
    }
}

// The grid stores edges in two arrays. One for up-down edges and another for left-right 
// edges. Each shared edge is stored only once. Looking up a tile's down edge actually 
// reads the up edge of the neighbor below it. Similarly, its right edge reads the left 
// edge of the neighbor to its right. Each array has one extra row or column, so tiles on 
// the border also have all four edges (for unified handling).
//
// The grid also keeps the positions of the wall tiles ('#'). A wrong guess during solving 
// can in theory leave a non-wall tile with no wires. That is invalid, but its edges look
// exactly like a wall's. Knowing which tiles are walls lets the solver tell them apart and
// abandon the dead-end guess.

#[derive(Clone)]
pub struct Grid {
    up: Vec<Vec<Edge>>,
    left: Vec<Vec<Edge>>,
    walls: HashSet<(usize, usize)>,
}

impl Grid {
    pub fn new(layout: &[Vec<char>]) -> Self {
        let rows = layout.len();
        let cols = layout.first().expect("empty layout").len();
        assert!(layout.iter().all(|l| l.len() == cols), "wrong line length");

        // initialize the grid with all unknown edges
        let mut grid = Self {
            up: vec![vec![Edge::Unknown; cols]; rows + 1],   
            left: vec![vec![Edge::Unknown; cols + 1]; rows],
            walls: HashSet::new(),
        };

        // set all border edges to empty
        for col in 0..cols {
            grid.set_edge(0, col, Side::Up, Edge::Empty);
            grid.set_edge(rows - 1, col, Side::Down, Edge::Empty);
        }
        for row in 0..rows {
            grid.set_edge(row, 0, Side::Left, Edge::Empty);
            grid.set_edge(row, cols - 1, Side::Right, Edge::Empty);
        }

        for (row, line) in layout.iter().enumerate() {
            for (col, &ch) in line.iter().enumerate() {
                let tile = Tile::from_char(ch).unwrap();
                
                // set edges according to tile type, ignore unknowns
                if tile != Tile::Unknown {
                    let (up, down, left, right) = tile.edges();
                    for (side, edge) in Side::iter().zip([up, down, left, right]) {
                        grid.set_edge(row, col, side, edge);
                    }
                }

                // remember wall position for later use
                if tile == Tile::Wall { 
                    grid.walls.insert((row, col)); 
                }
            }
        }
        grid
    }

    // Setting an edge to unknown after grid is initialized is considered a bug. The grid 
    // starts with all edges unknown and once an edge obtains a known state, there is no 
    // valid reason to ever revert it back.

    pub fn set_edge(&mut self, row: usize, col: usize, side: Side, edge: Edge) {
        assert!(edge != Edge::Unknown, "edge can't revert to unknown");
        match side {
            Side::Up => self.up[row][col] = edge,
            Side::Down => self.up[row + 1][col] = edge,
            Side::Left => self.left[row][col] = edge,
            Side::Right => self.left[row][col + 1] = edge,
        }
    }

    // four edges around a tile, as (up, down, left, right)
    pub fn edges_at(&self, row: usize, col: usize) -> (Edge, Edge, Edge, Edge) {
        (
            self.up[row][col],
            self.up[row + 1][col],
            self.left[row][col],
            self.left[row][col + 1],
        )
    }

    pub fn rows(&self) -> usize {
        self.left.len()
    }

    pub fn cols(&self) -> usize {
        self.up[0].len()
    }

    // whether the original layout had a wall ('#') at given position
    pub fn is_wall(&self, row: usize, col: usize) -> bool {
        self.walls.contains(&(row, col))
    }

    // Coords of the tile on the other side of a tile's edge. The edge must not be on the
    // border of the board (those are always known, so nothing ever sets them).
    
    pub fn neighbor(row: usize, col: usize, side: Side) -> (usize, usize) {
        match side {
            Side::Up => (row - 1, col),
            Side::Down => (row + 1, col),
            Side::Left => (row, col - 1),
            Side::Right => (row, col + 1),
        }
    }

    // Works out the tile at given position from the edges around it, ignoring edges that are
    // not known yet. Returns the tile kind only if exactly one kind matches with the known edges. 
    // Returns None when several agree (too few edges known) or when none does (contradiction).

    pub fn tile_at(&self, row: usize, col: usize) -> Option<Tile> {
        let (up, down, left, right) = self.edges_at(row, col);

        // unknown edge fits anything, known edges must be equal
        let fits = |a: Edge, b: Edge| a == Edge::Unknown || b == Edge::Unknown || a == b;

        let mut fitting = Tile::iter()
            .filter(|&t| t != Tile::Unknown)  // its edges match anything, so never a candidate
            .filter(|t| {
                let (u, d, l, r) = t.edges();
                fits(u, up) && fits(d, down) && fits(l, left) && fits(r, right)
            });

        match (fitting.next(), fitting.next()) {
            (Some(t), None) => Some(t),
            _ => None,
        }
    }
}

// Deduces as many edges as possible. The todo queue initiates with all tiles that have 
// an unknown edge. Then, for each tile taken off the queue, count wire and unknown edges:
//
//   - 2 wires already: every unknown edge must be empty
//   - wires + unknowns == 2: every unknown edge must be wire
//   - otherwise nothing can be decided yet
//
// Every edge set gives the tile on its other side new information, so that tile is added 
// to the queue unless it is already there. The process stops when the queue is empty, 
// nothing more can be deduced at that stage.

fn deduce(grid: &mut Grid) {
    let (rows, cols) = (grid.rows(), grid.cols());
    let mut queue = VecDeque::new();
    let mut queued = vec![vec![false; cols]; rows];  // flags for fast check what's in the queue

    for row in 0..rows {
        for col in 0..cols {
            let (up, down, left, right) = grid.edges_at(row, col);
            if [up, down, left, right].contains(&Edge::Unknown) {
                queue.push_back((row, col));
                queued[row][col] = true;
            }
        }
    }

    while let Some((row, col)) = queue.pop_front() {
        queued[row][col] = false;

        let (up, down, left, right) = grid.edges_at(row, col);
        let edges = [up, down, left, right];
        let wires = edges.iter().filter(|&&e| e == Edge::Wire).count();
        let unknowns = edges.iter().filter(|&&e| e == Edge::Unknown).count();

        let new_edge = if wires == 2 && unknowns > 0 { Edge::Empty }
            else if wires + unknowns == 2 && unknowns > 0 { Edge::Wire }
            else { continue };

        for side in Side::iter().filter(|&s| edges[s as usize] == Edge::Unknown) {
            grid.set_edge(row, col, side, new_edge);
            let (r, c) = Grid::neighbor(row, col, side);
            if !queued[r][c] {
                queued[r][c] = true;
                queue.push_back((r, c));
            }
        }
    }
}


// WARNING: scans the whole grid on every invocation, call it once and keep the result
fn loop_len(grid: &Grid) -> usize {
    let tiles = (0..grid.rows()).flat_map(|row| (0..grid.cols()).map(move |col| (row, col)));
    tiles.filter(|&(row, col)| !grid.is_wall(row, col)).count()
}

// returns true when every tile can still end up with exactly two wires, walls are ignored
fn is_solvable(grid: &Grid) -> bool {
    (0..grid.rows()).all(|row| (0..grid.cols()).all(|col| {
        if grid.is_wall(row, col) { return true; }
        let (up, down, left, right) = grid.edges_at(row, col);
        let edges = [up, down, left, right];
        let wires = edges.iter().filter(|&&e| e == Edge::Wire).count();
        let unknowns = edges.iter().filter(|&&e| e == Edge::Unknown).count();

        // at most 2 wires are set, and wires + undecided are still enough to reach 2
        wires <= 2 && wires + unknowns >= 2
    }))
}

// root of x in the union-find array, halving the path as it goes
fn find(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

// Union-find over tiles (index row * cols + col), joined by wire edges. Returns three vectors:
//
//   - `parent`: path root for every tile
//   - `size`: running count of tiles on given path, only `size[root]` is meaningful
//   - `closed`: size of each closed loop

fn components(grid: &Grid) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
    let (rows, cols) = (grid.rows(), grid.cols());
    let mut parent: Vec<usize> = (0..rows * cols).collect();
    let mut size = vec![1; rows * cols];
    let mut closed = Vec::new(); // sizes of cycles closed by a wire

    for row in 0..rows {
        for col in 0..cols {
            let this = row * cols + col;
            let (up, _, left, _) = grid.edges_at(row, col);
            let mut links = Vec::new();
            if col > 0 && left == Edge::Wire { links.push(this - 1); }
            if row > 0 && up == Edge::Wire { links.push(this - cols); }
            for other in links {
                let (a, b) = (find(&mut parent, this), find(&mut parent, other));
                if a == b {
                    closed.push(size[a]);
                } else {
                    parent[a] = b;
                    size[b] += size[a];
                }
            }
        }
    }
    (parent, size, closed)
}

// Stops the solver from closing a loop too early. The solution loop must pass through every
// tile that isn't a wall. Any loop that closes before covering them all is wrong.
//
//   - if a loop is already closed and doesn't cover every tile, the grid is a wrong
//   - an undecided edge joins two tiles that are already on the same path, is empty (wiring it
//     would close that path into a loop)

fn close_loops(grid: &mut Grid) -> Option<bool> {
    let (rows, cols) = (grid.rows(), grid.cols());
    let total = loop_len(grid);
    let (mut parent, size, closed) = components(grid);
    if closed.iter().any(|&n| n != total) { return None; }

    let mut changed = false;
    for row in 0..rows {
        for col in 0..cols {
            let this = row * cols + col;
            let (up, _, left, _) = grid.edges_at(row, col);
            if col > 0 && left == Edge::Unknown {
                let (a, b) = (find(&mut parent, this), find(&mut parent, this - 1));
                if a == b && size[a] < total { grid.set_edge(row, col, Side::Left, Edge::Empty); changed = true; }
            }
            if row > 0 && up == Edge::Unknown {
                let (a, b) = (find(&mut parent, this), find(&mut parent, this - cols));
                if a == b && size[a] < total { grid.set_edge(row, col, Side::Up, Edge::Empty); changed = true; }
            }
        }
    }
    Some(changed)
}

// Fills in the missing wires so that all tiles except walls end up on one single closed loop.
// Return value of None means there is no solution. First it fills in every edge whose state is 
// already decided by the current grid layout. That covers edges that can only go one way (see 
// `deduce`) and edges that would close a loop too early (see `close_loops`). When no moves are
// left, it guesses one edge. It works on a copy because a guess can be wrong. If the guess leads
// nowhere, it drops the copy and tries the opposite.

fn solve(mut grid: Grid) -> Option<Grid> {
    loop {
        // fill edges that could be determined from the layout
        deduce(&mut grid);

        // check if tiles can still end up with exactly two wires
        if !is_solvable(&grid) { return None; }
        
        // check for loops that close too early
        match close_loops(&mut grid) {
            None => return None,
            Some(true) => continue,
            Some(false) => break,
        }
    }

    let mut guess: Option<(usize, usize, Side)> = None; // (row, col, side)
    'search: for row in 0..grid.rows() {
        for col in 0..grid.cols() {

            // wall has no wires, ignore
            if grid.is_wall(row, col) { continue; }

            // find the first undecided side of the tile, or ignore entirely
            let (up, down, left, right) = grid.edges_at(row, col);
            let edges = [up, down, left, right];
            let Some(side) = Side::iter().find(|&s| edges[s as usize] == Edge::Unknown) else { continue };
            
            // count existing wires
            let wires = edges.iter().filter(|&&e| e == Edge::Wire).count();

            // add as candidate
            guess = Some((row, col, side));

            // stop further scanning if the tile already has exactly one wire
            if wires == 1 { break 'search; }
        }
    }

    // nothing left to guess, check if all tiles are connected into a single loop
    let Some((row, col, side)) = guess else {
        let (_, size, _) = components(&grid);
        let total = loop_len(&grid);
        return size.contains(&total).then_some(grid);
    };

    // try guessing both ways, keep the first one that works out, if neither does, it's hopeless
    for edge in [Edge::Wire, Edge::Empty] {
        let mut next = grid.clone();
        next.set_edge(row, col, side, edge);
        if let Some(solved) = solve(next) { return Some(solved); }
    }
    None
}

// total printing time in microseconds
fn printing_time(grid: &Grid) -> u64 {
    let mut total = 0;
    for row in 0..grid.rows() {
        for col in 0..grid.cols() {
            if let Some(base) = grid.tile_at(row, col).and_then(cost) {
                total += base as u64 * (1 + row as u64 + 1000 * col as u64);
            }
        }
    }
    total
}

fn main() {
    let path = env::args().nth(1).expect("usage: 09 <data-file>");
    let mut grid = Grid::new(&read_data(&path));

    //--- part 1 -----------------------------------------------------------------------------------

    let timer = Instant::now();

    deduce(&mut grid);
    println!("part 1: {} ({:.3} ms)", printing_time(&grid), elapsed(timer));  // 8037864807

    //--- part 2 -----------------------------------------------------------------------------------

    let timer = Instant::now();

    let solved = solve(grid).expect("no single loop fits the unknown tiles");
    println!("part 2: {} ({:.3} ms)", printing_time(&solved), elapsed(timer));  // 8717485859
}
