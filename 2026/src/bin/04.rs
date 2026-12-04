// puzzle: https://adventofcode.com/2026/day/4

use std::{env, fs};

fn read_data(path: &str) -> Vec<String> {
    let raw = fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("cannot read {path}: {err}"))
        .trim()
        .to_string();

    raw.lines().map(String::from).collect()
}

// Guess that the root is K characters long, starting with 1 since the shortest root wins. Deal 
// the string into K piles like cards. Pile 0 gets characters 0, k, 2k and so on, pile 1 gets 1, 
// k+1, 2k+1, and so on. As a result, each pile holds every character of one position of 
// the potential root. For a true root, all characters in a pile must be the same, or '?'. If all 
// piles comply, the guess is right and the root is a string of the pile characters, sequentially. 
// Note that if a pile is all '?', it could be any valid character.
//
// Rotation trick `(s + s)[1..].find(s)` doesn't work because the last root occurrence could may 
// be incomplete. Neither does head and tail comparison across guessed root length, because of '?' 
// wildcards. 

fn deal(s: &str, n: usize) -> Vec<Vec<u8>> {
    (0..n)
        .map(|i| s.bytes().skip(i).step_by(n).collect())
        .collect()
}

fn vote(pile: &[u8]) -> Option<u8> {
    let mut res: Option<u8> = None;
    for &c in pile.iter().filter(|&&c| c != b'?') {  // '?' is ignored
        match res {
            None => res = Some(c),  // first real character
            Some(r) if r != c => return None,  // character mismatch
            _ => {}
        }
    }
    Some(res.unwrap_or(b'r'))  // default to 'r' if only '?' seen
}

fn root(s: &str) -> String {
    // guess root length starting with shortest
    (1..=s.len())
        .find_map(|k| {
            // deal input string into piles
            let piles = deal(s, k);

            // gather votes from each pile
            let votes = piles.iter().map(|pile| vote(pile));

            // all piles must have a vote winner, collect stops at the first bad vote
            votes.collect::<Option<Vec<u8>>>()
        })
        .map(|bytes| String::from_utf8(bytes).unwrap())
        .unwrap_or_default()
}

fn main() {
    let path = env::args().nth(1).expect("usage: 04 <data-file>");
    let data = read_data(&path);

    //--- part 1 -----------------------------------------------------------------------------------

    let total: usize = data
        .iter()
        .map(|line| root(line).len())
        .sum();
    println!("part 1: {total}");  // 7995

    //--- part 2 -----------------------------------------------------------------------------------

    let all = data.concat();
    println!("part2: {}", root(&all).len());  // 1813
}
