// puzzle: https://adventofcode.com/2026/day/5

use itertools::Itertools;
use std::{
    collections::{HashSet, VecDeque},
    env, fs,
    iter::repeat_n,
};

fn read_data(path: &str) -> Vec<String> {
    let raw = fs::read_to_string(path).unwrap_or_else(|err| panic!("cannot read {path}: {err}"));

    // assume first line only hold the available buttons definition
    raw.lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .map(String::from)
        .collect()
}

// Re-parsing the button for every check is fast enough to be of concern. Another options 
// is to parse the buttons once into an enum representing a function. This would also fail 
// on unrecognized buttons early.

fn press(input: i64, button: &str) -> i64 {
    // [a]: append a digit to the right
    if let [b'[', b @ b'0'..=b'9', b']'] = button.as_bytes() {
        let a = i64::from(b - b'0');
        return if input == 0 { a } else { input * 10 + a };
    }

    // [*a]: multiply by single digit
    if let [b'[', b'*', b @ b'0'..=b'9', b']'] = button.as_bytes() {
        return input * i64::from(b - b'0');
    }

    // [/a]: divide by a single digit, rounded down
    if let [b'[', b'/', b @ b'0'..=b'9', b']'] = button.as_bytes() {
        return input.checked_div_euclid(i64::from(b - b'0')).unwrap_or(input);
    }

    // [a->b]: replace every digit A in the input with digit B
    if let [b'[', a @ b'0'..=b'9', b'-', b'>', b @ b'0'..=b'9', b']'] = button.as_bytes() {
        return input.to_string()
            .replace(char::from(*a), &char::from(*b).to_string())
            .parse()
            .expect("digit replacement overflowed i64");
    }

    // [oct': rewrite the input in octal
    if button == "[oct]" {
        let octal: i64 = format!("{:o}", input.unsigned_abs())
            .parse()
            .expect("octal representation overflowed i64");
        return octal * input.signum();
    }

    // [bksp]: drop the rightmost digit, a single digit becomes 0
    if button == "[bksp]" {
        return input / 10;  // truncates toward 0
    }

    // unrecognized button return input as-is
    input
}

fn main() {
    let path = env::args().nth(1).expect("usage: 05 <data-file>");
    let data = read_data(&path);

    //--- part 1 -----------------------------------------------------------------------------------

    // hashset: ignores duplicates, doesn't care about order
    let mut res: HashSet<i64> = HashSet::new();

    // Because button presses may repeat in a sequence, intertools `permutations` are of no use
    // since these never repeat an element. Use cartesian power instead.

    for k in 1..=3 {
        for combo in repeat_n(data.iter(), k).multi_cartesian_product() {
            let output = combo.into_iter().fold(0, |input, button| press(input, button));
            res.insert(output); // no-op if already present
        }
    }

    let sum: i64 = res.iter().sum();
    println!("part 1: {sum}");  // 25131

    //--- part 2 -----------------------------------------------------------------------------------

    // Buttons may repeat and there is no limit on the number of presses, so there are infinitely 
    // many sequences to evaluate. However, the display caps the input at 4 digits (or 9999). 
    // This means there are at most 10000 distinct states. Breadth-first search from 0 finds 
    // every reachable one.
    
    let mut res: HashSet<i64> = HashSet::from([0]);
    let mut queue: VecDeque<i64> = VecDeque::from([0]);

    while let Some(input) = queue.pop_front() {
        for button in &data {
            let mut output = press(input, button);
            if output > 9999 {
                output = input;  // would overflow the display, so the press does nothing
            }
            if res.insert(output) {
                queue.push_back(output);
            }
        }
    }

    let sum: i64 = res.iter().sum();
    println!("part 2: {sum}");  // 40235559
}
