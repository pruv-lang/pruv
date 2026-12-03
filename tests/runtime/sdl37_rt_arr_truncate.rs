fn main() {
    let mut a: Vec<i64> = vec![3; 5];
    a[0] = 9;
    a.truncate(5);
    let s0 = a.len() as i64;
    a.truncate(9);
    let s1 = a.len() as i64;
    a.truncate(2);
    let s2 = a.len() as i64 * 10 + a[0];
    let mut p: Vec<u8> = vec![200; 6];
    p.truncate(4);
    let s3 = p.len() as i64 + i64::from(p[3]);
    p.truncate(0);
    let s4 = p.len() as i64;
    p.push(7);
    let s5 = p.len() as i64 * 100 + i64::from(p[0]);
    let mut data: Vec<u8> = vec![11; 8];
    data.truncate(3);
    let s6 = data.len() as i64 + i64::from(data[2]);
    let mut f = vec![true; 4];
    f.truncate(1);
    let s7 = if f[0] { f.len() as i64 } else { 0 };
    let expected = s0 + 10 * s1 + 100 * s2 + 1000 * s3 + 10000 * s4 + 100000 * s5 + 10000000 * s6 + 1000000000 * s7;
    let result = sol::probe();
    assert_eq!(result, expected);
    println!("{result}");
}
