use sol::pruv_owned::PruvOwnedRaw as View;

unsafe extern "C" {
    fn pruv_abi_inspect(names: i64, strings: *const View, bits: i64, flags: *const View, out: *mut [i64; 4]);
}

fn view<T>(data: &mut [T]) -> View {
    View { data: data.as_mut_ptr().cast(), len: data.len() as i64, cap: data.len() as i64 }
}

fn raw(case: &str) {
    let mut out = [0i64; 4];
    let mut byte = [if case == "utf8" { 255u8 } else { 2 }];
    let mut element = [view(&mut byte)];
    if case == "overlap" { element[0].data = out.as_mut_ptr().cast(); }
    let mut names = view(&mut element);
    let bits = view(&mut byte);
    if case == "length" { names.cap = 0; }
    unsafe {
        match case {
            "none" => pruv_abi_inspect(0, std::ptr::null(), 0, std::ptr::null(), &mut out),
            "tag" => pruv_abi_inspect(2, std::ptr::null(), 0, std::ptr::null(), &mut out),
            "bool" => pruv_abi_inspect(0, std::ptr::null(), 1, &bits, &mut out),
            _ => pruv_abi_inspect(1, &names, 0, std::ptr::null(), &mut out),
        }
    }
    assert_eq!(out, [0; 4]);
}

fn main() {
    if let Some(case) = std::env::args().nth(1) { return raw(&case); }
    raw("none");
    for (case, message) in [
        ("tag", "2 (option tag)"), ("length", "1 (len of owned buffer)"),
        ("utf8", "0 (str UTF-8, byte offset)"), ("bool", "2 (bool"),
        ("overlap", "inspect: overlapping argument storage"),
    ] {
        let out = std::process::Command::new(std::env::current_exe().unwrap()).arg(case).output().unwrap();
        assert_eq!(out.status.code(), Some(101), "{case}");
        assert!(String::from_utf8_lossy(&out.stderr).contains(message), "{case}: {:?}", out.stderr);
    }
    assert_eq!(sol::mixed(&None, sol::pruv_owned::PruvOwned::from_str("abc")), 3);
    println!("{} {} {}", sol::total(&Some(vec![1, 2, 3]), &Some(vec!["abcd".to_string()])), sol::total(&None, &None), sol::total(&Some(vec![]), &Some(vec![])));
}
