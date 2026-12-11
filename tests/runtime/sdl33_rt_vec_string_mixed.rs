fn main() {
    let mut names = vec![String::from("alpha")];
    let own = String::from(names[0].as_str());
    names.push(own);
    names.push(String::from("zed"));
    let snapshot = names.clone();
    names.clear();
    let mut back = String::from("pre:");
    back.push_str(&snapshot[2]);
    names.push(back);
    names.push(String::from("omega"));
    let mut drained = snapshot.clone();
    drained.drain(0..2);
    assert_eq!(drained[0], "zed");
    assert_eq!(names[0], "pre:zed");
    drained.drain(..);
    let expected = drained.len() + names.len() * 10 + snapshot.len() * 100;
    assert_eq!(sol::probe(), expected as i64);
    println!("vec string mixed ok");
}
