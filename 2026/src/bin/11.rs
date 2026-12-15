// puzzle: https://adventofcode.com/2026/day/11

// Rule of thumb for the "program evaluation" problems:
//
//   - One or few inputs: simulate
//   - Many inputs, piece count manageable: forward composition with ranges
//   - Matching outputs to inputs: backward composition with ranges and merging

use std::{
    env,
    fs,
    time::Instant
};

fn elapsed(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0  // milliseconds
}

fn read_data(path: &str) -> Vec<String> {
    let raw = fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("cannot read {path}: {err}"))
        .trim()
        .to_string();

    raw.lines()
        .map(|line| line.strip_prefix("acc = ").unwrap_or(line).to_string())
        .collect()
}

fn output(input: i64, program: &[String]) -> i64 {
    let num = |s: &str| s.parse::<i64>().unwrap();
    let mut out = input;

    for line in program {
        let (op, cond) = line.split_once(" if ").unwrap_or((line, ""));

        let holds = match cond.split_whitespace().collect::<Vec<_>>()[..] {
            [] => true,
            ["acc", "<", n] => out < num(n),
            ["acc", ">", n] => out > num(n),
            _ => panic!("unknown condition: {cond:?}"),
        };
        if !holds {
            continue;
        }

        match op.split_whitespace().collect::<Vec<_>>()[..] {
            ["acc", "+", n] => out += num(n),
            [n, "-", "acc"] => out = num(n) - out,
            _ => panic!("unknown operation: {op:?}"),
        }
    }
    out
}

type Range = (i64, i64);

// joins ranges that overlap or touch into one, and returns them sorted
fn merge(mut ranges: Vec<Range>) -> Vec<Range> {
    ranges.sort();
    let mut out: Vec<Range> = Vec::new();
    for (lo, hi) in ranges {
        match out.last_mut() {
            Some(last) if lo <= last.1.saturating_add(1) => last.1 = last.1.max(hi),
            _ => out.push((lo, hi)),
        }
    }
    out
}

// parts of `ranges` inside `[a, b]`, an empty window (a > b) keeps nothing
fn clip(ranges: &[Range], (a, b): Range) -> Vec<Range> {
    ranges
        .iter()
        .filter_map(|&(lo, hi)| {
            let (lo, hi) = (lo.max(a), hi.min(b));
            (lo <= hi).then_some((lo, hi))
        })
        .collect()
}

// Returns COUNTS how many starting values make the program end with the given output.
//
// Can't try every starting value, so runs the program backwards instead. Begin with the one 
// known value, the output. Go through the instructions from last to first. For each, work out
// which values could have been there just before it. A value could have come from two places:
//
//   - The line did nothing, because its "if" clause was false. The value is unchanged, and it 
//     must be one for which the "if" is false.
//   - The line did its operation, because its "if" was true (or it has none). Undo the operation,
//     and the result must be one for which the "if" is true.
//
// Going backwards one value at a time is still not enough. Every line with an "if" can give two
// predecessors for each value, so the list of candidates keeps growing, and eventually fails on
// the real data.
//
// The solution uses the fact that "+" and "-" operations do the same thing to every number in 
// any given range (acc + n shifts, n - acc flips). A range goes in as one unbroken range and 
// comes out as one unbroken range, just moved. What makes a difference are the "if" conditions. 
// Some of them pass the condition and some do not, so the range is cut in two at the point where 
// the condition flips.
//
// So, keep ranges (i.e. their two ends), not individual numbers. Undoing a line moves both ends 
// together. A condition trims or splits a range at the cut point. Ranges that overlap or touch 
// are merged into one. We only ask whether a value can lead to the output, not how, so merging 
// loses nothing. This keep the list relatively short.
//
// After the first line of the program has run, what is left is every possible starting value.

fn inputs(output: i64, program: &[String]) -> i64 {
    let num = |s: &str| s.parse::<i64>().unwrap();

    // ranges of values at the current point in the program that end up as `output`
    let mut ys = vec![(output, output)];
 
    // walk the program instructions in reverse order
    for line in program.iter().rev() {
        let (op, cond) = line.split_once(" if ").unwrap_or((line, ""));

        // values the line would act on, or not, based on the condition
        let (fires, skipped): (Range, Range) = match cond.split_whitespace().collect::<Vec<_>>()[..] {
            
            // no condition, always acts, never skipped (1..0 is an empty range)
            [] => ((i64::MIN, i64::MAX), (1, 0)),

            // acc < n, acts below n, skipped from n up
            ["acc", "<", n] => ((i64::MIN, num(n) - 1), (num(n), i64::MAX)),

            // acc > n, acts above n, skipped from n down
            ["acc", ">", n] => ((num(n) + 1, i64::MAX), (i64::MIN, num(n))),

            _ => panic!("unknown condition: {cond:?}"),
        };

        // Operation undo function takes a range of values after the operation and returns the 
        // corresponding range of values before it. Each arm builds a different closure, and 
        // each closure has its own type, but the function must have a single type. `Box` puts 
        // it on the heap so its size no longer matters. `move` lets it keep its own copy of `n`.

        let undo: Box<dyn Fn(Range) -> Range> = match op.split_whitespace().collect::<Vec<_>>()[..] {
            
            // "acc + n" added n, so subtract it, range slides down by n
            ["acc", "+", n] => { let n = num(n); Box::new(move |(lo, hi)| (lo - n, hi - n)) }
            
            // "n - acc" is its own inverse, range is mirrored (low becomes high and vice versa)
            [n, "-", "acc"] => { let n = num(n); Box::new(move |(lo, hi)| (n - hi, n - lo)) }
            
            _ => panic!("unknown operation: {op:?}"),
        };

        // line was skipped, keep the known values that the condition would not act on
        let mut prev = clip(&ys, skipped);
        
        // line acted, undo it and keep only values the condition would act on
        prev.extend(clip(&ys.iter().map(|&r| undo(r)).collect::<Vec<_>>(), fires));
        
        // merge overlapping or touching ranges
        ys = merge(prev);
    }

    // add up how many values are in all the ranges (both ends count, hence + 1)
    ys.iter().map(|&(lo, hi)| hi - lo + 1).sum()
}

fn main() {
    let path = env::args().nth(1).expect("usage: 11 <data-file>");
    let data = read_data(&path);

    //--- part 1 -----------------------------------------------------------------------------------

    let timer = Instant::now();
    let res = output(2026, &data);
    println!("part 1: {res} ({:.3} ms)", elapsed(timer));  // 10899657

    //--- part 2 -----------------------------------------------------------------------------------

    let timer = Instant::now();
    let res = inputs(2026, &data);
    println!("part 2: {res} ({:.3} ms)", elapsed(timer));  // 174664516251382
}
