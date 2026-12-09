fn main() {
    let s = |r: sol::HostRecord| match r.value { sol::HostValue::Number(n) => format!("n{}/{}", n, r.k), sol::HostValue::Flag(b) => format!("f{}/{}", b, r.k) };
    let a = sol::HostRecord { value: sol::HostValue::Number(5), k: 7 };
    let b = sol::HostRecord { value: sol::HostValue::Flag(true), k: 8 };
    let c = sol::HostRecord { value: sol::HostValue::Flag(false), k: 9 };
    println!("{} {} {} {} {}", s(sol::host_identity(a)), s(sol::host_identity(b)), s(sol::flip(sol::HostRecord { value: sol::HostValue::Number(5), k: 1 })), s(sol::flip(c)), s(sol::flip(sol::HostRecord { value: sol::HostValue::Flag(true), k: 2 })));
}
