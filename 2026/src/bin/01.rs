// puzzle: https://adventofcode.com/2026/day/1

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    env,
    fs::File,
    io::{BufRead, BufReader},
};

fn read_data(path: &str) -> Vec<i32> {
    let reader = BufReader::new(
        File::open(path).unwrap_or_else(|err| panic!("cannot open {path}: {err}")),
    );

    let mut data: Vec<i32> = Vec::new();
    for line in reader.lines() {
        let line = line.unwrap_or_else(|err| panic!("cannot read {path}: {err}"));
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        data.push(
            line.parse()
                .unwrap_or_else(|err| panic!("bad integer {line:?}: {err}")),
        );
    }
    data
}

// In a binary heap the root is either the min or the max, depending on the provided `key`, and 
// the same applies to every subtree. This allows for cheap removal of the worst candidate. We 
// simply keep `size` items in the heap, push in another, and if there are too many, pop the root.

fn bounded_binary_heap<K: Ord>(
    data: &HashMap<i32, usize>,
    size: usize,
    key: impl Fn(usize, i32) -> K,
) -> Vec<i32> {
    let mut heap = BinaryHeap::with_capacity(size + 1);
    for (&n, &c) in data {
        heap.push((key(c, n), n));
        if heap.len() > size {
            heap.pop();
        }
    }
    heap.into_iter().map(|(_, n)| n).collect()
}

fn product(data: &[i32]) -> i64 {
    data.iter().map(|&n| i64::from(n)).product()
}

fn main() {
    let path = env::args().nth(1).expect("usage: 01 <data-file>");
    let data = read_data(&path);

    // count occurrence for each number in the set
    let mut counts: HashMap<i32, usize> = HashMap::new();
    for &n in &data {
        *counts.entry(n).or_insert(0) += 1;
    }

    //--- part 1 -----------------------------------------------------------------------------------

    let res = product(&bounded_binary_heap(&counts, 3, |c, n| Reverse((c, n))));
    println!("part 1: {}", res);  // 71020800

    //--- part 2 -----------------------------------------------------------------------------------

    let res = product(&bounded_binary_heap(&counts, 3, |c, n| (c, n)));
    println!("part 2: {}", res);  // 31507434
}
