// puzzle: https://adventofcode.com/2026/day/10

use std::{ 
    cmp::Reverse, 
    collections::{ BinaryHeap, HashMap, VecDeque }, 
    env, fs, 
    hash::Hash, 
    time::Instant
};

fn elapsed(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0  // milliseconds
}

// directional moves expressed as position offsets
const DIRS: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

// positions are recorded as flat row-major indices (row * cols + col)
struct Grid {
    cols: usize,
    rows: usize,
    walls: Vec<bool>,      // true = '#'
    robots: Vec<usize>,    // starting positions
    shelters: Vec<usize>,  // shelter positions
}

impl Grid {
    fn new(lines: &[&str]) -> Self {
        let rows = lines.len();
        let cols = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
        let mut walls = vec![true; cols * rows];  // ragged rows are padded with walls
        let mut robots = Vec::new();
        let mut shelters = Vec::new();

        for (row, line) in lines.iter().enumerate() {
            for (col, c) in line.chars().enumerate() {
                let i = row * cols + col;
                walls[i] = c == '#';
                match c {
                    '@' => robots.push(i),
                    'S' => shelters.push(i),
                    '#' | '.' => {}
                    _ => panic!("unexpected character '{c}' at {col},{row}"),
                }
            }
        }
        Grid { cols, rows, walls, robots, shelters }
    }

    // cell reached from `i` index by applying positional offset
    fn step(&self, i: usize, (dr, dc): (isize, isize)) -> Option<usize> {
        let (col, row) = ((i % self.cols) as isize + dc, (i / self.cols) as isize + dr);
        if col < 0 || row < 0 || col >= self.cols as isize || row >= self.rows as isize { return None; }
        let n = row as usize * self.cols + col as usize;
        (!self.walls[n]).then_some(n)
    }

    // neighboring reachable cells (walls / crystals are left out)
    fn neighbors(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        DIRS.iter().filter_map(move |&d| self.step(i, d))
    }
}

fn read_data(path: &str) -> Vec<Grid> {
    let raw = fs::read_to_string(path).unwrap_or_else(|err| panic!("cannot read {path}: {err}"));
    let lines: Vec<&str> = raw.lines()
        .map(|l| l.trim_end())
        .collect();
    lines.split(|l| l.is_empty()).filter(|g| !g.is_empty())
        .map(Grid::new)
        .collect()
}

// A* algorithm with unit step cost. Returns the length of the shortest path from start to 
// the goal state. Heuristic function must never overestimate. Returns None for a dead end.

fn astar<S: Clone + Eq + Hash + Ord>(
    start: S,
    is_goal: impl Fn(&S) -> bool,
    successors: impl Fn(&S) -> Vec<S>,
    heuristic: impl Fn(&S) -> Option<usize>,
) -> Option<usize> {
    // estimated cost of the start state, dead end start means no solution at all
    let h0 = heuristic(&start)?;

    // map to track cheapest known cost to reach each state
    let mut best: HashMap<S, usize> = HashMap::from([(start.clone(), 0)]);

    // minimum heap of states to evaluate, ordered by cost, cheapest first
    let mut todo = BinaryHeap::from([Reverse((h0, 0usize, start))]);

    while let Some(Reverse((_, g, state))) = todo.pop() {
        // skip stale, more expensive entries (these cannot be removed)
        if best.get(&state).is_some_and(|&b| b < g) { continue; }

        // heuristic never overestimates, the first goal popped is the cheapest one
        if is_goal(&state) { return Some(g); }

        for next in successors(&state) {
            // every next instruction costs exactly additional 1
            let ng = g + 1;

            // already reached this state at the same or lower cost, nothing to improve
            if best.get(&next).is_some_and(|&b| b <= ng) { continue; }

            // state that can never reach a goal is not worth queueing
            let Some(h) = heuristic(&next) else { continue; };

            // new best route found, remember it and schedule it for evaluation
            best.insert(next.clone(), ng);
            todo.push(Reverse((ng + h, ng, next)));
        }
    }

    // todo list exhausted, no goal is reachable
    None
}

// walking distance from every cell to the nearest of sources, usize::MAX = unreachable
fn distances_from(grid: &Grid, sources: &[usize]) -> Vec<usize> {
    let mut dist = vec![usize::MAX; grid.walls.len()];
    let mut queue: VecDeque<usize> = sources.iter().copied().collect();
    for &s in sources { dist[s] = 0; }
    while let Some(c) = queue.pop_front() {
        for n in grid.neighbors(c) {
            if dist[n] == usize::MAX {
                dist[n] = dist[c] + 1;
                queue.push_back(n);
            }
        }
    }
    dist
}

// Separates positions into separate regions, i.e. groups of open cells that can walk 
// to each other. Returns a region number for every cell, the same for all cells in one 
// region. Walls are labeled as usize::MAX.

fn label_regions(grid: &Grid) -> Vec<usize> {
    let mut label = vec![usize::MAX; grid.walls.len()];
    let mut count = 0;
    for start in 0..grid.walls.len() {
        if grid.walls[start] || label[start] != usize::MAX { continue; }
        let mut queue = VecDeque::from([start]);
        label[start] = count;
        while let Some(c) = queue.pop_front() {
            for n in grid.neighbors(c) {
                if label[n] == usize::MAX {
                    label[n] = count;
                    queue.push_back(n);
                }
            }
        }
        count += 1;
    }
    label
}

fn sorted(mut v: Vec<usize>) -> Vec<usize> {
    v.sort_unstable();
    v
}

// Lowest total walking distance needed to bring every robot to a different shelter. Counts 
// each robot's own shortest path as if it were alone on the grid, i.e. ignoring collisions.
// It's OK, because the A* heuristic only needs a lower bound on the real cost. We move one 
// robot one cell, so every robot needs at least as many instructions as its solo distance. 
// When robots cannot share a tile, it can force waiting or detours but never shorten a route.
//
// To finds the cheapest pairing without trying every one, we hand out shelters to the robots one 
// at a time, robot 0 first, then robot 1, and so on. Once some robots have been placed, the only 
// thing that matters for the rest is which shelters are now used up, not which robot took which. 
// So for every possible set of used shelters we keep just one number, the lowest total distance.
//
// The set of used shelters is stored as a single integer using a bitmap: bit S is 1 when
// shelter S is used. With 4 shelters, binary 0101 means shelters 0 and 2 are used.
//
// Start with no shelter used (i.e. cost 0). Take a set of used shelters we already know a cost 
// for. Say 2 robots are placed, so robot 2 is next. For each shelter robot 2 could still take,
// work out the new set (the old one plus that shelter) and its cost (old cost plus the robot's 
// distance to that shelter). The same new set can be reached from several older sets, so the table 
// keeps whichever cost is lowest and drops the others. When all N robots are placed, the answer 
// is the lowest cost among sets with N shelters used.

fn min_assignment(dist: &[Vec<usize>], pos: &[usize]) -> Option<usize> {
    let (n, m) = (pos.len(), dist.len());

    // dp[mask] = usize::MAX means "this set of shelters cannot be filled yet".
    let mut dp = vec![usize::MAX; 1 << m];
    dp[0] = 0;  // no robots assigned, no shelters taken, cost 0

    // mask is always reached from a smaller one (adding a bit), so ascending order is safe.
    for mask in 0..(1usize << m) {
        let k = mask.count_ones() as usize;  // robots 0..k already assigned, robot k is next
        if dp[mask] == usize::MAX || k >= n { continue; }  // unreachable, or all robots placed

        // try giving robot k each shelter that is still free
        for s in 0..m {
            if mask & (1 << s) != 0 { continue; }  // shelter s already taken
            let d = dist[s][pos[k]];
            if d == usize::MAX { continue; }  // robot k cannot reach shelter s

            // keep the cheaper of the routes into the new mask
            let nm = mask | (1 << s);
            dp[nm] = dp[nm].min(dp[mask] + d);
        }
    }

    // answer is the best mask in which exactly n shelters are taken (one per robot)
    (0usize..(1 << m)).filter(|mk| mk.count_ones() as usize == n)
        .map(|mk| dp[mk]).filter(|&v| v != usize::MAX).min()
}

// Finds the fewest instructions needed until every robot stands on a distinct shelter, where 
// one instruction moves one robot by one cell. Works on the robots and shelters of a single
// connected region. Robots are interchangeable, so states are kept sorted.

fn solve_region(grid: &Grid, robots: &[usize], shelters: &[usize]) -> Option<usize> {
    if robots.is_empty() { return Some(0); }
    if robots.len() > shelters.len() { return None; }

    let dist: Vec<Vec<usize>> = shelters.iter().map(|&s| distances_from(grid, &[s])).collect();

    astar(
        sorted(robots.to_vec()),
        |state| state.iter().all(|p| shelters.contains(p)),
        |state| {
            let mut next = Vec::new();
            for r in 0..state.len() {
                for nb in grid.neighbors(state[r]) {
                    if state.contains(&nb) { continue; }  // no two robots on one tile
                    let mut moved = state.clone();
                    moved[r] = nb;
                    next.push(sorted(moved));
                }
            }
            next
        },
        |state| min_assignment(&dist, state),
    )
}

// Finds the fewest instructions for the whole grid, where one instruction moves one robot.
//
// Walls split the grid into regions, and a robot can never leave its region. Robots in different 
// regions therefore never block each other, and as a result each region can be solved on its own. 
// Solving the whole grid in one search proved to be far slower as the number of combined robot 
// positions grows with every extra robot. This is why the second grid (12 robots) gets "stuck"
// without the region split.
//
// The A* heuristic is an optimistic guess of the instructions still needed, see `min_assignment`.

fn solve_one_at_a_time(grid: &Grid) -> Option<usize> {
    let label = label_regions(grid);
    let mut regions: HashMap<usize, (Vec<usize>, Vec<usize>)> = HashMap::new();
    for &r in &grid.robots { regions.entry(label[r]).or_default().0.push(r); }
    for &s in &grid.shelters { regions.entry(label[s]).or_default().1.push(s); }

    regions.values().map(|(robots, shelters)| solve_region(grid, robots, shelters)).sum()
}

// robot stays put if its target is a wall or is occupied by a robot that stays put
fn move_all(grid: &Grid, pos: &[usize], dir: (isize, isize)) -> Vec<usize> {
    let targets: Vec<Option<usize>> = pos.iter().map(|&p| grid.step(p, dir)).collect();
    let mut stuck: Vec<bool> = targets.iter().map(|t| t.is_none()).collect();

    loop {
        let mut changed = false;
        for i in 0..pos.len() {
            if stuck[i] { continue; }
            let t = targets[i].unwrap();
            if pos.iter().zip(&stuck).any(|(&p, &st)| st && p == t) {
                stuck[i] = true;
                changed = true;
            }
        }
        if !changed { break; }
    }

    sorted((0..pos.len()).map(|i| if stuck[i] { pos[i] } else { targets[i].unwrap() }).collect())
}

// Finds the fewest instructions for the whole grid, where every instruction moves ALL robots at
// once in the same direction (a robot facing a wall, or a robot that is stuck, stays put).
//
// The robots can no longer be solved separately, because one instruction affects all of them,
// so this is a single search over the positions of all robots together.
//
// The A* heuristic is an optimistic guess of the instructions still needed. For each robot, take
// its walking distance to the nearest shelter, then use the largest of those distances. Every
// robot moves at most one cell per instruction, so the robot that is farthest from any shelter
// needs at least that many instructions, no matter what the other robots do. The guess can be
// too low (the robots may block each other, or need different directions), but never too high,
// which is all A* requires to stay optimal.

fn solve_all_at_once(grid: &Grid) -> Option<usize> {
    if grid.robots.is_empty() { return Some(0); }
    if grid.robots.len() > grid.shelters.len() { return None; }

    let nearest = distances_from(grid, &grid.shelters);

    astar(
        sorted(grid.robots.clone()),
        |state| state.iter().all(|p| grid.shelters.contains(p)),
        |state| DIRS.iter().map(|&dir| move_all(grid, state, dir)).collect(),
        |state| {
            let h = state.iter().map(|&p| nearest[p]).max().unwrap();
            (h != usize::MAX).then_some(h)
        },
    )
}

fn main() {
    let path = env::args().nth(1).expect("usage: 10 <data-file>");
    let grids = read_data(&path);

    //--- part 1 -----------------------------------------------------------------------------------

    let timer = Instant::now();

    let mut product: u128 = 1;

    for (i, grid) in grids.iter().enumerate() {
        let steps = solve_one_at_a_time(grid)
            .unwrap_or_else(|| panic!("grid {} has no solution", i + 1));
        product *= steps as u128;
    }
    println!("part 1: {product} ({:.3} ms)", elapsed(timer));  // 38320128000

    //--- part 2 -----------------------------------------------------------------------------------

    let timer = Instant::now();
    let mut product: u128 = 1;

    for (i, grid) in grids.iter().enumerate() {
        let steps = solve_all_at_once(grid)
            .unwrap_or_else(|| panic!("grid {} has no solution", i + 1));
        product *= steps as u128;
    }
    println!("part 2: {product} ({:.3} ms)", elapsed(timer));  // 785366400
}
