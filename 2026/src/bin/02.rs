// puzzle: https://adventofcode.com/2026/day/2

use std::{env, fs};

const WAYPOINTS: &str = "roygbv";

fn read_data(path: &str) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("cannot read {path}: {err}"))
        .trim()
        .to_string()
}

fn waypoint_index(ch: char) -> usize {
    WAYPOINTS
        .find(ch)
        .unwrap_or_else(|| panic!("unexpected character {ch:?}"))
}

#[inline]
fn circular_dist(start: usize, end: usize, n: usize) -> usize {
    // start == end counts as a full circle, not 0
    if end > start {
        end - start
    } else {
        n - start + end
    }
}

fn total_dist(steps: &str) -> usize {
    let mut start: usize = WAYPOINTS.find('r').expect("'r' is in WAYPOINTS");
    let mut dist: usize = 0;

    for ch in steps.chars() {
        let end: usize = waypoint_index(ch);
        dist += circular_dist(start, end, WAYPOINTS.len());    
        start = end;
    }
    dist
}

fn main() {
    let path = env::args().nth(1).expect("usage: 02 <data-file>");
    let data = read_data(&path);

    //--- part 1 -----------------------------------------------------------------------------------

    let dist = total_dist(&data);
    println!("part 1: {dist}");  // 3880

    //--- part 2 -----------------------------------------------------------------------------------

    let mut todo: Vec<char> = data.chars().collect();
    let mut best = String::with_capacity(todo.len());

    let mut pos: usize = WAYPOINTS.find('r').expect("'r' is in WAYPOINTS");

    while !todo.is_empty() {
        // look for char in todo with the largest distance from current position
        let (i, &ch) = todo
            .iter()
            .enumerate()
            .max_by_key(|&(_, &ch)| circular_dist(pos, waypoint_index(ch), WAYPOINTS.len()))
            .expect("remaining is not empty");

        best.push(ch);
        pos = waypoint_index(ch);
        // swap is faster since we don't care about order
        todo.swap_remove(i);
    }
    
    let dist = total_dist(&best);
    println!("part 2: {dist}");  // 6391
}
