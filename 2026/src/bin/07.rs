// puzzle: https://adventofcode.com/2026/day/7

use std::{
    collections::{BTreeMap, HashMap},
    env, fs,
};

#[derive(Debug)]
enum Op {
    At { x: u32, y: u32 },
    Offset { from: String, dx: i32, dy: i32 },
    Between { a: String, b: String },
}

fn parse_op(line: &str) -> (String, Op) {
    let (id, rest) = line.split_once(" is ").unwrap();

    let op = if let Some(xy) = rest.strip_prefix("at ") {
        let (x, y) = xy.split_once(',').unwrap();
        Op::At { x: x.parse().unwrap(), y: y.parse().unwrap() }
    } else if let Some(ab) = rest.strip_prefix("between ") {
        let (a, b) = ab.split_once(" and ").unwrap();
        Op::Between { a: a.to_string(), b: b.to_string() }
    } else {
        let (d, from) = rest.split_once(" from ").unwrap();
        let (dx, dy) = d.split_once(',').unwrap();
        Op::Offset { from: from.to_string(), dx: dx.parse().unwrap(), dy: dy.parse().unwrap() }
    };

    (id.to_string(), op)
}

fn read_data(path: &str) -> Vec<(String, Op)> {
    let raw = fs::read_to_string(path).unwrap_or_else(|err| panic!("cannot read {path}: {err}"));
    raw.lines().map(parse_op).collect()
}

// greatest common divisor
fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

// Memoized depth-first search (DFS). Follows the operations from given `id` down until 
// the respective fixed positions are reached. Then applies the operations on the way back up. 
// Each id is solved once, so the cost is the number of ids it depends on. The limitation is 
// that the given `id` and everything it depends on must have an operation line of their own.

fn locate_dfs(id: &str, ops: &[(String, Op)]) -> (i32, i32) {
    fn visit<'a>(
        id: &'a str,
        ops: &'a [(String, Op)],
        memo: &mut HashMap<&'a str, (i32, i32)>,
    ) -> (i32, i32) {
        // no need to proceed if the position was already worked out
        if let Some(&pos) = memo.get(id) {
            return pos;
        }

        // if id has multiple operations, assume all lead to the same solution, use first one
        let (_, op) = ops.iter().find(|(i, _)| i == id).expect("no line for id");
        
        // process operation, continue deeper to resolve links
        let pos = match op {
            Op::At { x, y } => (*x as i32, *y as i32),
            Op::Offset { from, dx, dy } => {
                let (x, y) = visit(from, ops, memo);
                (x + dx, y + dy)
            }
            Op::Between { a, b } => {
                let (ax, ay) = visit(a, ops, memo);
                let (bx, by) = visit(b, ops, memo);
                ((ax + bx) / 2, (ay + by) / 2)
            }
        };

        // remember resolved position
        memo.insert(id, pos);
        pos
    }

    visit(id, ops, &mut HashMap::new())
}

// Gaussian elimination. All three operations are linear equations with the same integer 
// coefficients for both coordinates (meaning both could be solved at once):
//
//   A is at x,y           =>  1*A              =  (x, y)
//   B is dx,dy from X     =>  1*B - 1*A        =  (dx, dy)
//   C is between A and B  =>  2*C - 1*A - 1*B  =  (0, 0)
//
// To ensure results remain whole numbers, the elimination avoids division and only uses 
// addition or subtraction, with multiplication of the pivot. Assume the following:
//
//   A = 10
//   B - A = 4
//
// The pivot is the unknown we are aiming to eliminate from the equations and is typically based 
// on the shortest equation, here it is A. Removing it from the second equation means adding 
// pivot equation's to left and right sides, respectively. Here -A and +A cancel A:
//
//    B - A =  4
//   +    A = 10
//   -----------
//    B     = 14
//
// The multiplication takes care of different coefficients. Here addition does not eliminate A:
//
//   2A = 20
//   B - A = 4 
//
// The other line needs to be multiplied by 2 first, addition works after that, canceling A:
//
//    2B - 2A =  8
//  +      2A = 20
//  --------------
//    2B      = 28
//
// This repeats, removing one unknown per round, with `target` never becoming a pivot. Once 
// an equation contains nothing but `target`, it gives the answer. If the equations run out 
// before that happens, the data does not pin `target` down and there is no answer.

// one equation: coefficient by unknown (as index), and right-hand side (x, y)
type Equation = (BTreeMap<usize, i128>, (i128, i128));

fn locate_elim(target: &str, ops: &[(String, Op)]) -> Option<(i32, i32)> {
    // give (on first sight) each string id a numeric index (it's just easier to manage)
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut var = |id: &str| {
        let next = index.len();
        *index.entry(id.to_string()).or_insert(next)
    };

    // convert operations into linear equations
    let mut eqs: Vec<Equation> = Vec::new();
    for (id, op) in ops {
        // coefficient for each unknown id in the equation (by id's index)
        let mut cs: BTreeMap<usize, i128> = BTreeMap::new();
        
        // right-hand side, i.e. a point
        let rh = match op {
            Op::At { x, y } => {
                *cs.entry(var(id)).or_default() += 1;
                (*x as i128, *y as i128)
            }
            Op::Offset { from, dx, dy } => {
                *cs.entry(var(id)).or_default() += 1;
                *cs.entry(var(from)).or_default() -= 1;
                (*dx as i128, *dy as i128)
            }
            Op::Between { a, b } => {
                *cs.entry(var(id)).or_default() += 2;
                *cs.entry(var(a)).or_default() -= 1;
                *cs.entry(var(b)).or_default() -= 1;
                (0, 0)
            }
        };
        
        // ignore empty coefficients, multiple operations on the same key may cancel each other
        cs.retain(|_, c| *c != 0);
        eqs.push((cs, rh));
    }
    
    let target_i = *index.get(target)?;

    while !eqs.is_empty() {
        // select equation with smallest number of unknowns, remove it from the list
        let eq_i = (0..eqs.len()).min_by_key(|&i| eqs[i].0.len()).unwrap();
        let (eq_cs, eq_rh) = eqs.swap_remove(eq_i);

        // look for a pivot other than the target
        let Some(&pivot_i) = eq_cs.keys().find(|&&u| u != target_i) else {

            // only target unknown is left in the equation
            match eq_cs.get(&target_i) {
                // c * target equals the point at the right-hand, divide to get answer
                Some(&c) if eq_rh.0 % c == 0 && eq_rh.1 % c == 0 => {
                    return Some(((eq_rh.0 / c) as i32, (eq_rh.1 / c) as i32));
                }
                // there is no answer if division above is not exact (failed guard)
                Some(_) => return None,
                // equation reduced to 0 = 0, ignore and move on
                None => continue, 
            }
        };

        // pivot's coefficient from the picked pivot equation
        let eq_pivot_c = eq_cs[&pivot_i];

        // for each remaining equation: its coefficients and its right-hand side (point)
        for (cur_cs, cur_rh) in eqs.iter_mut() {

            // pivot's coefficient in this equation, ignore the equation if the pivot is absent
            let Some(&cur_pivot_c) = cur_cs.get(&pivot_i) else { continue };

            // pivot equation has `eq_pivot_c` copies of the unknown we are removing,
            // the current equation has `cur_pivot_c` copies of it.
            // multiply this equation by `eq_pivot_c`, so it has `cur_pivot_c * eq_pivot_c` copies,
            // then subtract `cur_pivot_c` copies of the pivot equation, which cancels the pivot
            
            // multiply current equation by pivot's coefficient to match amount of unknown
            for c in cur_cs.values_mut() {
                *c *= eq_pivot_c;
            }
            
            // subtract pivot equation from the current one to cancel unknown out
            for (&u, &c) in &eq_cs {
                *cur_cs.entry(u).or_default() -= cur_pivot_c * c;
            }

            // the same multiply and subtract for the right hand side
            *cur_rh = (
                cur_rh.0 * eq_pivot_c - eq_rh.0 * cur_pivot_c,
                cur_rh.1 * eq_pivot_c - eq_rh.1 * cur_pivot_c,
            );
            
            // throw out unknowns with empty coefficients, these no longer matter
            cur_cs.retain(|_, c| *c != 0);

            // to keep the numbers small, divide everything by the greatest common divisor
            let div = cur_cs.values().fold(gcd(cur_rh.0, cur_rh.1), |d, &c| gcd(d, c));
            if div > 1 {
                cur_cs.values_mut().for_each(|c| *c /= div);
                *cur_rh = (cur_rh.0 / div, cur_rh.1 / div);
            }
        }
    }
    None
}

fn main() {
    let path = env::args().nth(1).expect("usage: 07 <data-file>");
    let ops = read_data(&path);

    // Part 1 is solvable by simply locating the SHOVEL name in the list of instructions 
    // and following the operations. This doesn't work for part 2 as X is only mentioned 
    // as an operation's argument. Spreading outward from the known points is not enough,
    // "between" operations seem to chain into loops where several ids are unknown at once.

    //--- part 1 -----------------------------------------------------------------------------------

    let (x, y) = locate_dfs("SHOVEL", &ops);
    println!("part 1: {x},{y}");  // 16570,19483

    // the elimination approach gives the same answer
    assert_eq!(locate_elim("SHOVEL", &ops), Some((x, y)));

    //--- part 2 -----------------------------------------------------------------------------------

    let (x, y) = locate_elim("X", &ops).expect("X cannot be located");
    println!("part 2: {x},{y}");  // 19764,17662
}
