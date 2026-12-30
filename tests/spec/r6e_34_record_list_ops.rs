#[derive(Clone, Copy)]
struct Cell {
    content: u32,
}

fn checksum(v: &[Cell]) -> i64 {
    let mut acc = 0i64;
    for x in v {
        acc = (acc * 31 + i64::from(x.content)) % 1_000_003;
    }
    (acc * 31 + v.len() as i64) % 1_000_003
}

fn count_up(n: usize) -> Vec<Cell> {
    (0..n).map(|i| Cell { content: i as u32 + 1 }).collect()
}

fn scenario(n: usize, m: usize, by: usize) -> i64 {
    let cell = |content| Cell { content };
    let mut a = count_up(n);
    a.copy_within(0..n - by, by);
    let first = checksum(&a);
    a.resize(m, cell(7));
    let second = checksum(&a);
    a.copy_within(by.., 0);
    let third = checksum(&a);
    let mut b = vec![cell(9); m];
    let half = m / 2;
    b[..half].copy_from_slice(&a[..half]);
    let mut v = count_up(m);
    v[m - half..].copy_from_slice(&count_up(half));
    let fourth = (checksum(&b) * 31 + checksum(&v)) % 1_000_003;
    b.fill(cell(3));
    let fifth = checksum(&b);
    v.resize(by, cell(5));
    let sixth = checksum(&v);
    ((((first * 37 + second) % 1_000_003 * 37 + third) % 1_000_003 * 37 + fourth) % 1_000_003 * 37
        + fifth * 41
        + sixth)
        % 1_000_003
}

fn main() {
    for n in [0, 1, 5, 64] {
        for m in [0, 1, 8, 33, 64] {
            for by in [0, 1, 4, n, m] {
                if by > n || by > m {
                    continue;
                }
                assert_eq!(
                    sol::scenario(n as i64, m as i64, by as i64),
                    scenario(n, m, by),
                    "n={n} m={m} by={by}"
                );
            }
        }
    }
}
