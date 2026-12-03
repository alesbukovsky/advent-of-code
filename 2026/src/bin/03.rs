// puzzle: https://adventofcode.com/2026/day/3

use std::{env, fs};

fn read_data(path: &str) -> Vec<Vec<u8>> {
    let raw = fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("cannot read {path}: {err}"))
        .trim()
        .to_string();

    raw.lines().map(|l| l.bytes().collect()).collect()
}

fn main() {
    let path = env::args().nth(1).expect("usage: 03 <data-file>");
    let data = read_data(&path);

    //--- part 1 -----------------------------------------------------------------------------------

    // Find a top-left corner candidate (A). Continue to the end of the line, any '#' found
    // is a potential top-right corner candidate (B). For every A->B edge, a bottom C->D edge 
    // should also exist the same distance down. Forward-only search prevents counting a square 
    // more than once.

    let mut squares = 0;
    for (ay, row) in data.iter().enumerate() {
        // collect all '#' columns in this row
        let cols: Vec<usize> = row
            .iter()
            .enumerate()
            .filter(|&(_, &c)| c == b'#')
            .map(|(x, _)| x)
            .collect();

        for (i, &ax) in cols.iter().enumerate() {
            // 'a' is a top-left corner, 'b' is a top-right corner
            for &bx in &cols[i + 1..] {
                // distance between 'a' and 'b', same distance applies to bottom corners
                let by = ay + (bx - ax);
                // row with expected bottom edge, or an early exit
                let Some(bottom) = data.get(by) else { break };
                if bottom.get(ax) == Some(&b'#') && bottom.get(bx) == Some(&b'#') {
                    squares += 1;
                }
            }
        }
    }
    println!("part 1: {squares}");  // 298

    //--- part 2 -----------------------------------------------------------------------------------

    // Any two '#' cells can be form the A->B edge of a square. To avoid counting the same square
    // more than once, consider only edges pointing right, or right-and-down, in clockwise 
    // direction. Distance vector (V) represents the movement along the X and Y axes from A to B. 
    // Rotating V by 90 degrees clockwise gives the next edges, B-C and A->D. Note that expected 
    // C and D may fall outside of the grid.
    
    // safe coordinates check
    let is_hash = |x: i32, y: i32| {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return false;
        };
        data.get(y).and_then(|row| row.get(x)) == Some(&b'#')
    };

    // collect all '#' coordinates
    let hashes: Vec<(i32, i32)> = data
        .iter()
        .enumerate()
        .flat_map(|(y, row)| {
            row.iter()
                .enumerate()
                .filter(|&(_, &c)| c == b'#')
                .map(move |(x, _)| (x as i32, y as i32))
        })
        .collect();

    let mut squares = 0;
    // any two hashes can form A->B edge
    for (i, &(ax, ay)) in hashes.iter().enumerate() {
        for &(bx, by) in &hashes[i + 1..] {
            // distance vector as movement along X and Y axis
            let (vx, vy) = (bx - ax, by - ay);
            // only right and right-down edge is considered
            if vx <= 0 || vy < 0 {
                continue;
            }
            // turn distance vector 90 degrees clockwise 
            let (wx, wy) = (-vy, vx);
            // check for possible C and D corners
            if is_hash(bx + wx, by + wy) && is_hash(ax + wx, ay + wy) {
                squares += 1;
            }
        }
    }
    println!("part 2: {squares}");  // 1119
}
