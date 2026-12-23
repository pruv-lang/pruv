fn main() {
    let mut c = sol::Cap { credits: 7, starved: true, last: 3, small: 2 };
    println!("{}", sol::step(&mut c, 5));
    println!("{} {}", c.last, sol::peek(c));
    std::panic::set_hook(Box::new(|_| {}));
    let bad = [
        (sol::Cap { credits: 1001, starved: false, last: 0, small: 0 }, 1),
        (sol::Cap { credits: 1, starved: true, last: 9, small: 0 }, 5),
        (sol::Cap { credits: 1, starved: false, last: 9, small: 250 }, 5),
    ];
    for (c0, now) in bad {
        let mut c = c0;
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| sol::step(&mut c, now)));
        match r {
            Ok(x) => println!("accepted {}", x),
            Err(e) => println!("{} last={}", e.downcast_ref::<String>().cloned().unwrap_or_default(), c.last),
        }
    }
    let r = std::panic::catch_unwind(|| sol::peek(sol::Cap { credits: -6, starved: false, last: 0, small: 0 }));
    println!("{}", r.err().and_then(|e| e.downcast_ref::<String>().cloned()).unwrap_or_default());
}
