use std::process::Command;

fn main() {
    if let Some(mode) = std::env::args().nth(1) {
        match mode.as_str() {
            "zero" => { sol::ceil(7, 0); }
            "min-div" => { sol::quotient(i64::MIN, -1); }
            "min-rem" => { sol::remainder(i64::MIN, -1); }
            "expanded-div" => { sol::checked_quotient(i64::MIN); }
            "expanded-rem" => { sol::checked_remainder(i64::MIN); }
            "i32-min" => { sol::narrow(i32::MIN, -1); }
            "sum" => { sol::total(&[i64::MAX, 1]); }
            "length" => sol::blit(&mut [0], &[1, 2], 1, 2),
            "bounds" => sol::blit(&mut [], &[1], 1, 1),
            "source" => sol::blit(&mut [0], &[], 1, 1),
            _ => unreachable!(),
        }
        return;
    }
    assert_eq!(sol::direct_contract(i64::MIN), i64::MIN);
    assert_eq!(sol::checked_remainder(-7), -7);
    assert_eq!(sol::contract_quotient(-3), -3);
    assert_eq!(sol::ceil(7, 3), 3);
    assert_eq!(sol::ceil(0, 3), 0);
    assert_eq!(sol::remainder(-7, 2), -1);
    assert_eq!(sol::remainder(7, -2), 1);
    for mode in ["zero", "min-div", "min-rem", "expanded-rem", "expanded-div", "i32-min", "sum", "length", "bounds", "source"] {
        let out = Command::new(std::env::current_exe().unwrap()).arg(mode).output().unwrap();
        assert_eq!(out.status.code(), Some(101), "{mode}: {:?}", out.stderr);
        let expected = if matches!(mode, "length" | "source") { "7" } else { "" };
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), expected, "{mode}");
    }
}
