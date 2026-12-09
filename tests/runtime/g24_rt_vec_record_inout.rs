use sol::{Log, Q, Tag};

fn tag(name: &str, w: i64) -> Tag { Tag { name: name.to_string(), w } }

fn main() {
    let mut q = vec![
        Q { id: "ab".into(), tags: vec![tag("x", 1), tag("yy", 2)], inner: Some(tag("i", 5)) },
        Q { id: "c".into(), tags: vec![], inner: None },
    ];
    let mut log = Log { last: String::new(), n: 0, w: 0 };
    println!("{} {} {}", sol::scan(&mut log, &q), log.n, log.w);
    q.push(Q { id: "defg".into(), tags: vec![tag("z", 3)], inner: Some(tag("j", -4)) });
    q[0].inner = None;
    println!("{} {} {}", sol::scan(&mut log, &q), log.n, log.w);
    println!("{}", log.last);
    println!("{}", sol::scan(&mut log, &vec![]));
}
