// puzzle: https://adventofcode.com/2026/day/6

use std::{
    collections::{BTreeMap, VecDeque},
    env, fs,
};

// returns an undirected adjacency map, not raw inputs
fn read_data(path: &str) -> BTreeMap<u32, Vec<u32>> {
    let raw = fs::read_to_string(path).unwrap_or_else(|err| panic!("cannot read {path}: {err}"));

    let mut adj: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for line in raw.lines() {
        let (a, rest) = line.split_once('-').expect("missing '-'");
        let a: u32 = a.parse().unwrap();
        for b in rest.split(',').map(|b| b.parse::<u32>().unwrap()) {
            adj.entry(a).or_default().push(b);
            adj.entry(b).or_default().push(a);
        }
    }
    adj
}

// walks from the corner via `first` to the next corner; returns (nodes on the edge, that corner)
fn edge(lights: &BTreeMap<u32, Vec<u32>>, corner: u32, first: u32) -> (usize, u32) {
    let counts = |n: u32| lights[&n].len();
    let (mut prev, mut cur, mut nodes) = (corner, first, 2);
    while counts(cur) == 3 {
        let next = lights[&cur].iter().copied().find(|&n| n != prev && counts(n) < 4);
        (prev, cur) = (cur, next.expect("edge node without onward neighbor"));
        nodes += 1;
    }
    (nodes, cur) // loop exits on the far corner, so cur is it
}

// number of hops from `start` to every light
fn bfs(lights: &BTreeMap<u32, Vec<u32>>, start: u32) -> BTreeMap<u32, i32> {
    let mut dist = BTreeMap::from([(start, 0)]);
    let mut queue = VecDeque::from([start]);
    while let Some(n) = queue.pop_front() {
        for &m in &lights[&n] {
            if !dist.contains_key(&m) {
                dist.insert(m, dist[&n] + 1);
                queue.push_back(m);
            }
        }
    }
    dist
}

type Pos = (i32, i32);

#[derive(Clone, Copy)]
struct Orientation {
    flip: bool,
    rx: i32,
    ry: i32,
}

/// new grid address for the original after orienting it
fn orient(addr: Pos, o: Orientation) -> Pos {
    let (p, q) = if o.flip { (addr.1, addr.0) } else { addr };
    (o.rx * p, o.ry * q)
}

/// real coordinates of a grid address after orienting it and shifting it
fn coords(addr: Pos, o: Orientation, shift: Pos) -> Pos {
    let (x, y) = orient(addr, o);
    (x + shift.0, y + shift.1)
}

fn main() {
    let path = env::args().nth(1).expect("usage: 06 <data-file>");
    let lights = read_data(&path);

    //--- part 1 -----------------------------------------------------------------------------------
    
    // count to how many lights each light connects to (2 = grid corner, 3 = grid edge)
    let counts = |n: u32| lights[&n].len();

    // find a corner, any node exactly 2 connections
    let corner_a = lights.keys().copied().find(|&n| counts(n) == 2).expect("no corner");

    // find grid size by walking from corner_a along each of its two edges
    let sides = &lights[&corner_a];
    let (len_ab, corner_b) = edge(&lights, corner_a, sides[0]);
    let (len_ac, _corner_c) = edge(&lights, corner_a, sides[1]);

    // To find the center, start by walk along the first edge to its middle (half the edge length).
    // At each light, step to the neighbor that isn't the one we came from and has fewer than 4
    // connections, i.e. ignore interior lights.

    let (mut prev, mut cur) = (corner_a, sides[0]);

    for _ in 1..(len_ab - 1) / 2 {
        let next = lights[&cur].iter().copied().find(|&n| n != prev && counts(n) < 4);
        (prev, cur) = (cur, next.expect("edge node without onward neighbor"));
    }

    // From here, walk inward half the length of the second edge. The first step is to the one
    // neighbor with 4 connections. After that, keep going straight. At each light (C) we have 
    // to tell the straight neighbor (X) from the sideways ones (S):
    //
    //    D - P - D
    //.   |   |   |   
    //    S - C - S
    //        | 
    //        X
    //
    // S and P both touch D, so besides C they have D in common. X and P have only C in common.
    // So go to the neighbor that has exactly one light (C) in common with P, which is X.

    let inward = lights[&cur].iter().copied().find(|&n| counts(n) == 4);
    
    (prev, cur) = (cur, inward.expect("no inward neighbor"));
    for _ in 1..(len_ac - 1) / 2 {
        let next = lights[&cur].iter().copied().find(|&n| {
            n != prev && lights[&n].iter().filter(|x| lights[&prev].contains(x)).count() == 1
        });
        (prev, cur) = (cur, next.expect("no straight neighbor"));
    }

    println!("part 1: {cur}");  // 1079

    //--- part 2 -----------------------------------------------------------------------------------

    // known real coordinates of selected lights
    let known: [(u32, Pos); 3] = [
        (1, (47, 30)), 
        (2, (29, 59)), 
        (3, (56, 35))
    ];

    /// the light whose real coordinates we need to find
    const LIGHT: u32 = 2026;

    // Assign a grid address (column, row) to every light. This is done by measuring distance 
    // (i.e. number of hops) to a light from two corners, A and B. The light's address is than 
    // computed relative to A's address (0, 0) and B's address (length - 1, 0).

    let dist_a = bfs(&lights, corner_a);
    let dist_b = bfs(&lights, corner_b);
    let grid = |n: u32| -> Pos {
        let j = (dist_a[&n] + dist_b[&n] - (len_ab as i32 - 1)) / 2;
        (dist_a[&n] - j, j)
    };

    // How the grid aligns with real coordinates is unknown. There are 8 possible orientations 
    // to evaluate, combinations of three yes/no choices: whether rows become columns, whether 
    // the rows are in reverse order, and whether the columns are in reverse order.
    //
    // For each candidate, place light 1 in the oriented grid and compute the shift that moves 
    // it to its known real coordinates. Apply the same shift to lights 2 and 3. If they also 
    // land on their known coordinates, this orientation is correct, and the same shift gives 
    // the real coordinates of every other light.
    
    let mut fit = None;
    
    for flip in [false, true] {
        for rx in [1, -1] {
            for ry in [1, -1] {
                let o = Orientation { flip, rx, ry };
                let (id0, a0) = known[0];

                // what is the new address of first known light in the oriented grid
                let o0 = orient(grid(id0), o);

                // what is the shift to align new address with real coordinates
                let shift = (a0.0 - o0.0, a0.1 - o0.1);

                // check if all known lights can align using the same shift
                if known.iter().all(|&(id, addr)| coords(grid(id), o, shift) == addr) {
                    fit = Some((o, shift));
                }
            }
        }
    }
    
    let (o, shift) = fit.unwrap();
    println!("part 2: {:?}", coords(grid(LIGHT), o, shift));  // 31,40
}
