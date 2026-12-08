use sol::pruv_elements::{FeedV, PruvRecordOption};
use sol::pruv_owned::PruvOwned;

extern "C" {
    fn pruv_abi_newer(slot: *const i64, have: i64) -> i64;
}

fn main() {
    // Deliberately invalid descriptor words must be ignored for None.
    let mut raw = [0, 0, -1, -1, -1];
    if std::env::args().nth(1).as_deref() == Some("invalid-tag") {
        raw[0] = 256;
        unsafe { pruv_abi_newer(raw.as_ptr(), 0); }
        panic!("accepted an invalid option tag");
    }
    assert_eq!(unsafe { pruv_abi_newer(raw.as_ptr(), 0) }, 0);
    let bad = std::process::Command::new(std::env::current_exe().unwrap()).arg("invalid-tag").output().unwrap();
    assert_eq!(bad.status.code(), Some(101));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("pruv: invalid representation: 256 (option tag)"));
    let f = PruvRecordOption::Some(FeedV { release: 9, version: PruvOwned::<u8>::from_slice(b"1.2") });
    println!("{} {} {}", sol::newer(&f, 3), sol::newer(&f, 9), sol::newer(&PruvRecordOption::None, 0));
}
