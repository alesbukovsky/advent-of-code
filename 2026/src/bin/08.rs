// puzzle: https://adventofcode.com/2026/day/8

use std::{ env, fs, time::Instant };

// milliseconds elapsed since timer was started
fn elapsed(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn read_data(path: &str) -> (String, usize, usize) {
    let raw = fs::read_to_string(path).unwrap_or_else(|err| panic!("cannot read {path}: {err}"));
    let mut lines = raw.lines();
    let mut field = |prefix: &str| -> String {
        lines
            .next()
            .and_then(|l| l.strip_prefix(prefix))
            .unwrap()
            .trim()
            .to_string()
    };

    (
        field("Seed:"), 
        field("Password start:").parse().expect("invalid start"),
        field("Password length:").parse().expect("invalid length")
    )
}

// A function to compute the step whose chunk holds the desired index. It also 
// returns the overall string length after that step. The arguments are the desired 
// index and the seed length.

type StepFn = fn(usize, usize) -> (usize, usize);

/// Closed form: n(n+1)/2 >= d where d = idx - seed_len + 1, solved with the quadratic formula.
fn step_calculated(idx: usize, seed_len: usize) -> (usize, usize) {
    let d = (idx - seed_len + 1) as f64;
    let mut n = ((1.0 + 8.0 * d).sqrt() - 1.0) / 2.0;
    n = n.ceil();
    let step = n as usize;
    (step, seed_len + step * (step + 1) / 2)
}

/// Same result, found by adding 1, 2, 3, ... to the length until it passes `idx`.
fn step_walked(idx: usize, seed_len: usize) -> (usize, usize) {
    let mut len = seed_len;
    let mut step = 0;
    while len <= idx {
        step += 1;
        len += step;
    }
    (step, len)
}

// The string is never built, it would be far too long, especially for part 2 index. Instead, 
// each wanted position is traced back to the earlier position it was copied from, until it 
// lands inside the known seed string. Find the step that adds the chunk containing the desired 
// index. Its offset on the chunk, reversed, leads to the index in the string this character was 
// copied from. If that original index is within the seed string, we have the character for that 
// index. If not, the whole lookup repeats with the new index.

/// find the original index the given index was copied from
fn origin(idx: usize, seed_len: usize, step_fn: StepFn) -> usize {
    // which step would make the string long enough to contain `idx`
    let (step, len) = step_fn(idx, seed_len);
    
    // relative position (offset) of the index in the chunk
    let chunk_start = len - step;
    let offset = idx - chunk_start;
    
    // Step N copied character positions (N .. N + N), which means string indexes 
    // (N - 1 .. N - 1 + N - 1), or simplified (N - 1 .. 2N - 2). Since the chunk 
    // is appended reversed, the offset moves the source index BACK from the LAST 
    // index of the source string (2N - 2). Hence the (2N - 2 - O) formula.

    2 * step - 2 - offset
}

// overall loop to discover original character based on the index in the (virtual) string
fn char_at(mut idx: usize, seed: &str, step_fn: StepFn) -> char {
    while idx >= seed.len() {
        idx = origin(idx, seed.len(), step_fn);
    }
    seed.as_bytes()[idx] as char
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();

    let path = args.iter().find(|a| !a.starts_with("--")).expect("usage: 08 <data-file> [--walk]");
    let (seed, start, length) = read_data(path);

    // REMEMBER: `start` is a 1-based count, meaning the start-th character!

    // Just to illustrate the difference in running time, two ways of getting the step that
    // bring the string up to necessary length are implemented. `step_walked` iterates over
    // 1..N steps and is progressively slower for large strings. `step_calculated`, applied
    // by default, uses a formula and has a constant time for any string length.

    let walk = args.iter().any(|a| a == "--walk");
    let step_fn: StepFn = if walk { step_walked } else { step_calculated };

    // A range-based lookup (i.e. resolving the start and end once, splitting at chunk boundaries) 
    // would intuitively look more efficient. In practice, resolving each character separately is 
    // already fast, with the calculated step lookup, so the range approach is not needed.

    //--- part 1 -----------------------------------------------------------------------------------

    let timer = Instant::now();

    let res: String = (start - 1..start - 1 + length)
        .map(|idx| char_at(idx, &seed, step_fn))
        .collect();
    println!("part 1: {res} ({:.3} ms)", elapsed(timer));  // hnnrsmtrnbhrpsmh

    //--- part 2 -----------------------------------------------------------------------------------

    let timer = Instant::now();

    let start = start + 100_000_000_000_000;
    let res: String = (start - 1..start - 1 + length)
        .map(|idx| char_at(idx, &seed, step_fn))
        .collect();
    println!("part 2: {res} ({:.3} ms)", elapsed(timer));  // shmtrnbpprhmtbps
}
