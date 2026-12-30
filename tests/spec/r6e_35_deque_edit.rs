use std::collections::VecDeque;

fn line(id: i64) -> (i64, i64) {
    (id, id % 3)
}

fn checksum(d: &VecDeque<(i64, i64)>) -> i64 {
    let mut acc = 0i64;
    for &(id, cells) in d {
        acc = ((acc * 31 + id % 1_000_003) % 1_000_003 * 31 + cells) % 1_000_003;
    }
    (acc * 31 + d.len() as i64) % 1_000_003
}

fn scenario(n: usize, i: usize, j: usize, turns: usize) -> i64 {
    let mut d = VecDeque::new();
    for k in 0..n {
        d.push_back(line(k as i64));
    }
    for _ in 0..turns {
        let l = d.pop_front().unwrap();
        d.push_back(l);
    }
    d.insert(i, line(n as i64 + 1));
    let first = checksum(&d);
    let l = d.remove(i).unwrap();
    d.insert(j, l);
    d.swap(i, j);
    d.swap(0, 1);
    let second = checksum(&d);
    let gone = d.remove(j).unwrap();
    let kept = gone.0 % 1_000_003;
    let last = d.pop_back().unwrap().0 % 1_000_003;
    d.insert(0, gone);
    let third = checksum(&d);
    d.truncate(i);
    d.truncate(200);
    let fourth = checksum(&d);
    ((((first * 37 + second) % 1_000_003 * 37 + third) % 1_000_003 * 37 + fourth) % 1_000_003 * 37
        + kept * 41
        + last)
        % 1_000_003
}

fn main() {
    for n in [3, 4, 5, 8, 16, 17, 64] {
        for i in [0, 1, 2, n / 2, n - 2, n - 1] {
            for j in [0, 1, n / 2, n - 2, n - 1] {
                if i == j || i >= n {
                    continue;
                }
                for turns in [0, 1, 3, n / 2, n - 1] {
                    assert_eq!(
                        sol::scenario(n as i64, i as i64, j as i64, turns as i64),
                        scenario(n, i, j, turns),
                        "n={n} i={i} j={j} turns={turns}"
                    );
                }
            }
        }
    }
}
