// puzzle: https://adventofcode.com/2026/day/12

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, VecDeque},
    env,
    fs,
    time::Instant
};

use strum::{EnumIter, IntoEnumIterator};

fn elapsed(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0  // milliseconds
}

const NONE: u64 = u64::MAX;

// sides of a room or of a block of rooms, the numbers are used as the low bits of a door key
#[derive(Clone, Copy, PartialEq, EnumIter)]
enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Side {
    fn from_bits(bits: u64) -> Side {
        Side::iter().nth(bits as usize).expect("a side is two bits")
    }
}

struct Room {
    template: Vec<Vec<char>>, 
    maze: Vec<Vec<bool>>,
}

fn read_data(path: &str) -> HashMap<char, Room> {
    let raw = fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("cannot read {path}: {err}"));

    // lines of each room, keyed by its name (case-sensitive, and can be a digit)
    let mut sections: Vec<(char, Vec<&str>)> = Vec::new();
    for line in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(rest) = line.strip_prefix("Room \"") {
            sections.push((rest.chars().next().unwrap(), Vec::new()));
        } else {
            sections.last_mut().expect("diagram before any room header").1.push(line);
        }
    }

    // first half of the lines is the template, second half is the maze
    sections
        .into_iter()
        .map(|(name, lines)| {
            let n = lines.len() / 2;
            let template = lines[..n].iter().map(|l| l.chars().collect()).collect();
            let maze = lines[n..].iter().map(|l| l.chars().map(|c| c == '.').collect()).collect();
            (name, Room { template, maze })
        })
        .collect()
}

// A door is a cell on the edge of a room. A block of rooms has many of them on each side. Door is 
// identified by its side and its offset along that side, packed into a key as `offset * 4 + side`, 
// so sorting keys orders by offset first.

fn to_key(side: Side, offset: u64) -> u64 {
    offset * 4 + side as u64
}

fn from_key(key: u64) -> (Side, u64) {
    (Side::from_bits(key & 3), key >> 2)
}

// A block is a single room or a grid of rooms. This is what the outside world sees, its
// doors, and the fewest steps between every pair of doors that are connected through the 
// inside. Only doors that link to some other door are kept. A door with nothing behind it
//  is an irrelevant dead end.

struct Block {
    doors: Vec<u64>,              // door keys, sorted
    links: Vec<(u32, u32, u64)>,  // (door index, door index, steps), each pair once
}

impl Block {
    fn index_of(&self, door: u64) -> Option<usize> {
        self.doors.binary_search(&door).ok()
    }
}

// block made of a single room, BFS through the maze from each of its four doors
fn room_block(maze: &[Vec<bool>]) -> Block {
    let n = maze.len();
    
    // door cells are in the middle of each side of the room
    let mid = n / 2;

    // cells in order of `Side`
    let cells = [(0, mid), (mid, n - 1), (n - 1, mid), (mid, 0)];
    assert!(cells.iter().all(|&(r, c)| maze[r][c]), "a door is not open");

    // steps[a][b]: shortest way from door a to door b, NONE if there is no way
    let mut steps = [[NONE; 4]; 4];
    for (a, &start) in cells.iter().enumerate() {
        
        // bfs from this door over all the empty spaces
        let mut dist = vec![vec![NONE; n]; n];
        dist[start.0][start.1] = 0;
        let mut queue = VecDeque::from([start]);
        
        while let Some((r, c)) = queue.pop_front() {
            
            // up, down, left, right, but never off the maze
            for (dr, dc) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
                let (nr, nc) = (r as i64 + dr, c as i64 + dc);
                if nr < 0 || nc < 0 || nr >= n as i64 || nc >= n as i64 {
                    continue;
                }
                let (nr, nc) = (nr as usize, nc as usize);
                if maze[nr][nc] && dist[nr][nc] == NONE {
                    dist[nr][nc] = dist[r][c] + 1;
                    queue.push_back((nr, nc));
                }
            }
        }
        
        // read off the distance to each door
        for (b, &end) in cells.iter().enumerate() {
            steps[a][b] = dist[end.0][end.1];
        }
    }

    // keep only the doors linked to at least one other door
    let linked = |a: Side| Side::iter().any(|b| b != a && steps[a as usize][b as usize] != NONE);
    let doors: Vec<u64> = Side::iter().filter(|&a| linked(a)).map(|a| to_key(a, 0)).collect();
    
    // position of a door in the list above
    let idx = |side: Side| doors.iter().position(|&d| d == to_key(side, 0)).unwrap() as u32;
    
    // one link per pair of linked doors, each pair only once
    let mut links = Vec::new();
    for a in Side::iter() {
        for b in Side::iter().filter(|&b| b as usize > a as usize) {
            let steps = steps[a as usize][b as usize];
            if steps != NONE {
                links.push((idx(a), idx(b), steps));
            }
        }
    }
    Block { doors, links }
}

// A graph is a template laid out with a block in every position. Each node is a door of one 
// of the blocks. Edges are the links inside a block plus the one step between two doors that 
// touch in neighboring blocks.

struct Graph {
    start: Vec<usize>,      // edges of node `u` are `edges[start[u]..start[u + 1]]`
    edges: Vec<(u32, u64)>, // (node, steps)
    border: Vec<u64>,       // key on the border of the whole layout, or NONE if inside
}

// Turns a template into a graph that can be searched for the shortest ways.
//
// The template is a grid of room names. Each name stands for a block, looked up in `subs`, and
// every block is `w` rooms wide. The blocks are laid out in the grid just like the names are,
// and the doors of all of them become the nodes of the graph. Then the nodes are connected:
//
//   - doors of the same block, by the links the block already knows, with their steps
//   - doors that touch in neighboring blocks, always by a single step
//
// The doors on the outer edge of the whole grid are marked with their position along that edge.
// These are the only ones the level above gets to see. The other doors, between the blocks
// inside the grid, are only stepping stones.
//
// The edges are packed into one flat list, with a start index for each node, because the graph is
// searched many times and this is faster than a list per node.

fn build(template: &[Vec<char>], subs: &HashMap<char, Block>, w: u64) -> Graph {
    let n = template.len();
    let sub = |i: usize, j: usize| &subs[&template[i][j]];

    // number the doors of all blocks one after another
    let mut base = vec![0usize; n * n];
    let mut total = 0usize;
    for i in 0..n {
        for j in 0..n {
            base[i * n + j] = total;
            total += sub(i, j).doors.len();
        }
    }

    let mut border = vec![NONE; total];
    let mut pairs: Vec<(u32, u32, u64)> = Vec::new();

    for i in 0..n {
        for j in 0..n {
            let p = sub(i, j);
            let b = base[i * n + j];

            // doors on the outer edge of the whole layout, `w` is the width of one block
            for (d, &door) in p.doors.iter().enumerate() {
                let (side, off) = from_key(door);
                border[b + d] = match side {
                    Side::Top if i == 0 => to_key(Side::Top, j as u64 * w + off),
                    Side::Bottom if i == n - 1 => to_key(Side::Bottom, j as u64 * w + off),
                    Side::Left if j == 0 => to_key(Side::Left, i as u64 * w + off),
                    Side::Right if j == n - 1 => to_key(Side::Right, i as u64 * w + off),
                    _ => NONE,
                };
            }

            // links inside the block
            for &(x, y, steps) in &p.links {
                pairs.push(((b + x as usize) as u32, (b + y as usize) as u32, steps));
            }

            // one step to the block on the right and to the one below
            for (d, &door) in p.doors.iter().enumerate() {
                let (side, off) = from_key(door);
                let (ni, nj, facing) = match side {
                    Side::Right if j + 1 < n => (i, j + 1, Side::Left),
                    Side::Bottom if i + 1 < n => (i + 1, j, Side::Top),
                    _ => continue,
                };
                if let Some(e) = sub(ni, nj).index_of(to_key(facing, off)) {
                    pairs.push(((b + d) as u32, (base[ni * n + nj] + e) as u32, 1));
                }
            }
        }
    }

    // pack into a flat list of edges per node, every edge goes both ways
    let mut start = vec![0usize; total + 1];
    for &(x, y, _) in &pairs {
        start[x as usize + 1] += 1;
        start[y as usize + 1] += 1;
    }
    for u in 0..total {
        start[u + 1] += start[u];
    }
    let mut fill = start.clone();
    let mut edges = vec![(0u32, 0u64); start[total]];
    for &(x, y, steps) in &pairs {
        edges[fill[x as usize]] = (y, steps);
        fill[x as usize] += 1;
        edges[fill[y as usize]] = (x, steps);
        fill[y as usize] += 1;
    }
    Graph { start, edges, border }
}

// Using Dijkstra, finds the fewest steps from the given nodes to every node, stops once `done` 
// says to. Returns the nodes it reached so the caller can read and reset them.
//
// Contrary to the basic room maze solution (see `room_block`) BFS is not suitable here. It 
// counts EDGES, which is only right when every edge costs the same. In a room maze every move 
// costs 1 step. Here an edge costs either 1 (the hop between two touching blocks) or a lot more 
// (a link through the inside of a block).
//
// Dijkstra takes the nodes in the order of their total cost so far, the closest first. When a
// node is taken off the heap its cost is final, because any other way to it would go through 
// nodes that are already at least as far away, so it cannot be cheaper.

fn dijkstra(
    g: &Graph,
    sources: &[u32],
    dist: &mut [u64],
    mut done: impl FnMut(u32, u64) -> bool,
) -> Vec<u32> {
    let mut touched = Vec::new();
    let mut heap = BinaryHeap::new();
    for &s in sources {
        dist[s as usize] = 0;
        touched.push(s);
        heap.push(Reverse((0u64, s)));
    }
    while let Some(Reverse((d, u))) = heap.pop() {
        if d > dist[u as usize] {
            continue;
        }
        if done(u, d) {
            break;
        }
        for &(v, steps) in &g.edges[g.start[u as usize]..g.start[u as usize + 1]] {
            let nd = d + steps;
            if nd < dist[v as usize] {
                if dist[v as usize] == NONE {
                    touched.push(v);
                }
                dist[v as usize] = nd;
                heap.push(Reverse((nd, v)));
            }
        }
    }
    touched
}

// Describes a bigger block, the template with a smaller block in every position, as seen from
// the outside. 
// 
// Only the doors on the edge of the whole grid are visible, so the only thing to find out is 
// the fewest steps between each pair of them. To do that, turn the grid into a graph (see `build`) 
// and, starting from each edge door in turn, search for how far all the other edge doors are. 
// The doors inside the grid are only stepping stones for the search, not part of the answer.
//
// Edge doors that cannot reach each other get no link. An edge door that reaches no other edge
// door at all is a dead end and does not appear in the block.

fn compose(template: &[Vec<char>], subs: &HashMap<char, Block>, w: u64) -> Block {
    let g = build(template, subs, w);

    // doors on the edge of the whole grid, the only ones the new block describes
    let outer: Vec<u32> = (0..g.border.len() as u32).filter(|&u| g.border[u as usize] != NONE).collect();

    // steps from the current start door, shared by all searches and reset after each
    let mut dist = vec![NONE; g.border.len()];

    // one entry per pair of linked edge doors: (door key, door key, steps)
    let mut found: Vec<(u64, u64, u64)> = Vec::new();

    for &s in &outer {
        // search from this edge door, and stop as soon as every edge door has been reached
        let mut left = outer.len();
        let touched = dijkstra(&g, &[s], &mut dist, |u, _| {
            if g.border[u as usize] != NONE {
                left -= 1;
            }
            left == 0
        });

        // steps to every other edge door reached, each pair only once (smaller key first)
        for &t in &touched {
            let (ks, kt) = (g.border[s as usize], g.border[t as usize]);
            if kt != NONE && ks < kt {
                found.push((ks, kt, dist[t as usize]));
            }
        }

        // clear the distances so the next search starts clean
        for &t in &touched {
            dist[t as usize] = NONE;
        }
    }

    // doors that appear in at least one pair, sorted and without duplicates
    let mut doors: Vec<u64> = found.iter().flat_map(|&(a, b, _)| [a, b]).collect();
    doors.sort_unstable();
    doors.dedup();

    // links refer to doors by their position in that list
    let idx = |k: u64| doors.binary_search(&k).unwrap() as u32;
    let links = found.iter().map(|&(a, b, steps)| (idx(a), idx(b), steps)).collect();
    Block { doors, links }
}

// fewest steps from any door on the left edge to any door on the right edge of the layout
fn crossing(template: &[Vec<char>], subs: &HashMap<char, Block>, w: u64) -> Option<u64> {
    let g = build(template, subs, w);
    let on = |u: u32, side: Side| g.border[u as usize] != NONE && from_key(g.border[u as usize]).0 == side;
    let left: Vec<u32> = (0..g.border.len() as u32).filter(|&u| on(u, Side::Left)).collect();

    let mut dist = vec![NONE; g.border.len()];
    let mut best = None;
    dijkstra(&g, &left, &mut dist, |u, d| {
        if on(u, Side::Right) {
            best = Some(d);
        }
        best.is_some()
    });
    best
}

// The finished map is far too big to build, 19 rooms wide becomes 19^9 rooms wide after 8
// expansions, each of them a 19x19 maze. However, from the outside a room looks like a few 
// "pipes", i.e. which of its four doors are linked and with how many steps. Work this out
// once per room, by walking it.
//
// An expanded grid of rooms is just a bigger block with doors along its sides, and from the
// outside it looks like "pipes" again, i.e. some of the edge doors linked, with a number of 
// steps between them. Only the doors on the edge of the grid matter, nobody outside can enter 
// the grid through a door in the middle of it. The doors between the rooms inside are used only 
// as stepping stones to find the shortest way. Keep only the edge-to-edge answers. Repeat this 
// with the bigger block representing a room for the next level up. After eight cycles the block 
// "covers" the entire map.
//
// A block n levels up has 4 * 19^n doors along its edge. Describing every pair of them would be 
// hopeless. But a door only matters if it links to another door on the edge of the same block, 
// because that is the only way a path coming in can get out again. A door that links to nothing
// is irrelevant. In the puzzle input most rooms link only some of their doors, so there is 
// a high count of such dead ends that could be ignored, keeping the solving cost down. Note that
// an input where most doors are linked would very likely make the upper levels blow up.
//
// The last level does not need the whole description. It only needs the shortest way from any
// door on the left edge to any door on the right edge, which is one search from all of them
// at once.

fn solve(rooms: &HashMap<char, Room>, expansions: u32) -> u64 {
    // solve each basic room as a block of its own
    let mut level: HashMap<char, Block> = rooms
        .iter()
        .map(|(&name, room)| (name, room_block(&room.maze)))
        .collect();

    // block of the current level is `w` rooms wide
    let mut w = 1u64;
    for _ in 0..expansions {
        // next level: every room name stands for a grid of blocks of the level below
        level = rooms
            .iter()
            .map(|(&name, room)| (name, compose(&room.template, &level, w)))
            .collect();

        // blocks got 19 times wider
        w *= rooms[&'T'].template.len() as u64;
    }

    // the map is T's template of blocks, find the shortest way from its left to its right edge
    crossing(&rooms[&'T'].template, &level, w).expect("no way across")
}

fn main() {
    let path = env::args().nth(1).expect("usage: 12 <data-file>");
    let rooms = read_data(&path);

    //--- part 1 -----------------------------------------------------------------------------------

    let timer = Instant::now();

    let res = solve(&rooms, 8);
    println!("part 1: {res} ({:.3} ms)", elapsed(timer));  // 874313188251952

    //--- part 2 -----------------------------------------------------------------------------------
    
    println!("part 2: puzzle has only one part");
}
