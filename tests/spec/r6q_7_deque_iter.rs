use std::collections::VecDeque;

fn scenario(n: i64, turns: i64) -> i64 {
    let mut d: VecDeque<(i64, Vec<i64>, bool)> = (0..n)
        .map(|k| (k, vec![k; (k % 4) as usize], k % 3 != 1))
        .collect();
    let mut xs: VecDeque<i64> = (0..n).map(|k| k % 3).collect();
    for _ in 0..turns {
        let l = d.pop_front().unwrap();
        d.push_back(l);
        let x = xs.pop_front().unwrap();
        xs.push_back(x);
    }
    let mut acc = 0i64;
    for l in &d {
        acc = (acc * 31 + l.0) % 1_000_003;
        for c in &l.1 {
            acc = (acc * 31 + c) % 1_000_003;
        }
    }
    let mut n = 0i64;
    for (i, &x) in xs.iter().enumerate() {
        if x == 0 {
            n = (n + 1) % 1_000_003;
        }
        if i == 0 {
            n = (n + 7) % 1_000_003;
        }
    }
    for &c in xs.iter().rev() {
        n = (n * 3 + c % 7 + 7) % 1_000_003;
    }
    acc + n
}

fn main() {
    for n in [2, 3, 4, 5, 8, 16, 17, 64] {
        for turns in [0, 1, 3, n / 2, n - 1] {
            assert_eq!(sol::scenario(n, turns), scenario(n, turns), "n={n} turns={turns}");
        }
    }
}
