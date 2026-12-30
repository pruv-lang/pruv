use std::collections::VecDeque;

fn checksum(ids: impl Iterator<Item = i64>) -> i64 {
    let (mut acc, mut n) = (0i64, 0i64);
    for id in ids {
        acc = (acc * 31 + id % 1_000_003) % 1_000_003;
        n += 1;
    }
    (acc * 31 + n) % 1_000_003
}

fn scenario(n: i64, turns: i64, cutoff: i64) -> i64 {
    let mut v: Vec<i64> = (0..n).collect();
    v.retain(|k| k % 3 == 0);
    let first = checksum(v.iter().copied());
    let mut d: VecDeque<i64> = (0..n).collect();
    for _ in 0..turns {
        let r = d.pop_front().unwrap();
        d.push_back(r);
    }
    d.retain(|&k| k >= cutoff);
    let second = checksum(d.iter().copied());
    let mut xs: Vec<i64> = (0..n).map(|k| (k * 7) % 11).collect();
    xs.retain(|&x| x < 5);
    let third = checksum(xs.iter().copied());
    ((first * 37 + second) % 1_000_003 * 37 + third) % 1_000_003
}

fn lines_scenario(n: i64, turns: i64, cutoff: i64) -> i64 {
    let mut d: VecDeque<(i64, i64, bool)> = (0..n).map(|k| (k, k % 4, k % 3 != 1)).collect();
    for _ in 0..turns {
        let l = d.pop_front().unwrap();
        d.push_back(l);
    }
    d.retain(|l| l.2);
    d.retain(|l| l.0 >= cutoff);
    let mut acc = 0i64;
    for l in &d {
        acc = (acc * 31 + l.0) % 1_000_003;
        acc = (acc * 31 + l.1) % 1_000_003;
    }
    (acc * 31 + d.len() as i64) % 1_000_003
}

fn main() {
    for n in [2, 3, 4, 5, 8, 16, 17, 64] {
        for turns in [0, 1, 3, n / 2, n - 1] {
            for cutoff in [0, 1, n / 2, n - 1, 64] {
                assert_eq!(
                    sol::scenario(n, turns, cutoff),
                    scenario(n, turns, cutoff),
                    "n={n} turns={turns} cutoff={cutoff}"
                );
                assert_eq!(
                    sol::lines_scenario(n, turns, cutoff),
                    lines_scenario(n, turns, cutoff),
                    "lines n={n} turns={turns} cutoff={cutoff}"
                );
            }
        }
    }
}
