// Both generated bindings take borrowed UTF-16, including lone surrogates.
#[allow(warnings)]
mod bindings;
#[allow(warnings)]
mod cancel;
#[allow(warnings)]
mod sync;
use std::io::{self, BufRead};
fn units(s: &str) -> Vec<u16> {
    s.split(',')
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap())
        .collect()
}
fn main() {
    let units16 = |s: &str| s.encode_utf16().collect::<Vec<_>>();
    let (pat, flags, text, tpl) = (units16("a"), units16("g"), units16("aa"), units16("x"));
    for after in [0, 1] {
        assert_eq!(
            cancel::match_all_cancel(&pruv_fs::new_cancel(after), &pat, &flags, &text, 0, 100),
            [4]
        );
        assert_eq!(
            cancel::replace_cancel(
                &pruv_fs::new_cancel(after),
                &pat,
                &flags,
                &text,
                0,
                100,
                &tpl
            ),
            [4]
        );
    }
    // Cancellation before the final no-match search, and none for a finished non-global replace.
    let cancel_at = |after: i64, f: &[u16]| {
        cancel::replace_cancel(&pruv_fs::new_cancel(after), &pat, f, &text, 0, 100, &tpl)
    };
    assert_eq!(cancel_at(2, &flags), [4]);
    assert_eq!(cancel_at(1, &[]), sync::replace_text(&pat, &[], &text, 0, 100, &tpl));
    let bad = units16("(a+)+$");
    let suffix = units16(&("a".repeat(50) + "b"));
    let prefixed = units16(&("x".to_owned() + &"a".repeat(50) + "b"));
    let late = units16("x|(a+)+$");
    for mode in ["g", "gu"] {
        let f = units16(mode);
        let y = units16(&format!("{mode}y"));
        macro_rules! verify {
            ($m:ident) => {{
                assert_eq!($m::exec(&bad, &f, &suffix, 0, 100), [2]);
                assert_eq!($m::match_all(&bad, &f, &suffix, 0, 100), [2]);
                assert_eq!($m::replace_text(&bad, &f, &suffix, 0, 100, &tpl), [2]);
                assert_eq!($m::exec(&bad, &y, &prefixed, 0, 100), [1, 0]);
                assert_eq!($m::exec(&bad, &y, &prefixed, 1, 100), [2]);
                // A budget error after an earlier match discards the partial segments.
                assert_eq!($m::replace_text(&late, &f, &prefixed, 0, 100, &tpl), [2]);
            }};
        }
        verify!(sync);
        verify!(bindings);
        let never = pruv_fs::new_cancel(-1);
        assert_eq!(cancel::replace_cancel(&never, &late, &f, &prefixed, 0, 100, &tpl), [2]);
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let a: Vec<_> = line.split('|').collect();
        let (p, f, t, i, b, r) = (
            units(a[1]),
            units(a[2]),
            units(a[3]),
            a[4].parse().unwrap(),
            a[5].parse().unwrap(),
            units(a[6]),
        );
        macro_rules! call {
            ($m:ident) => {
                match a[0] {
                    "exec" => $m::exec(&p, &f, &t, i, b),
                    "matchAll" => $m::match_all(&p, &f, &t, i, b),
                    "replace" => $m::replace_text(&p, &f, &t, i, b, &r),
                    _ => panic!("unknown operation"),
                }
            };
        }
        let rust = call!(sync);
        if a[0] == "replace" {
            // An uncancelled worker gives the synchronous result.
            let never = pruv_fs::new_cancel(-1);
            assert_eq!(cancel::replace_cancel(&never, &p, &f, &t, i, b, &r), rust, "{line}");
        }
        let llvm = call!(bindings);
        assert_eq!(rust, llvm, "{line}");
        println!("{rust:?}");
    }
}
