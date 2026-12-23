fn main() {
    // hand Rust: Vec<Turn> with owned fields, truncate drops the removed records, reverse swaps in place
    struct Turn { prompt: String, reply: String, replies: i64, clipped: bool, tags: Vec<i64> }
    let turn = |p: &str, r: &str, n: i64| Turn { prompt: p.into(), reply: r.into(), replies: n, clipped: n > 2, tags: vec![n, n + 1] };
    let mut ts = vec![turn("a", "A", 1)];
    ts.reverse();
    ts.extend([turn("b", "B", 2), turn("c", "C", 3), turn("d", "D", 4)]);
    ts.truncate(9);
    ts.reverse();
    ts.truncate(3);
    let a = i64::from(ts[0].prompt.as_bytes()[0]);
    let b = i64::from(ts[2].reply.as_bytes()[0]);
    let c = ts[1].replies;
    ts.truncate(2);
    ts.reverse();
    let d = i64::from(ts[0].prompt.as_bytes()[0]);
    let e = ts[0].tags.len() as i64 + ts[1].replies;
    let f = i64::from(ts[1].clipped);
    ts.truncate(0);
    let expected = a + b * 10 + c * 100 + d * 1000 + e * 100000 + f * 1000000 + ts.len() as i64 + 7 * 10000000;
    let result = sol::probe();
    assert_eq!(result, expected);
    println!("{result}");
}
