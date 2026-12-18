#![cfg(target_os = "macos")]

use std::fs;
use std::process::Command;

fn success(cmd: &mut Command) -> String {
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn relink_same_object() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(
        dir.join("lib.rs"),
        r#"
        #[no_mangle] pub extern "C" fn alpha() -> u32 { 1 }
        #[no_mangle] pub extern "C" fn beta() -> u32 { 2 }
        #[no_mangle] pub extern "C" fn gamma() -> u32 { 3 }
    "#,
    )
    .unwrap();
    success(Command::new("rustc").current_dir(dir).args([
        "--crate-type=cdylib",
        "--emit=obj",
        "lib.rs",
        "-o",
        "lib.o",
    ]));
    let link = || {
        let mut cmd = Command::new("cc");
        cmd.current_dir(dir).args(["-dynamiclib", "lib.o"]);
        cmd
    };
    let order = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_pruv-order"));
        cmd.current_dir(dir);
        cmd
    };
    success(link().args(["-o", "base.dylib"]));
    fs::write(dir.join("profile"), "_gamma\n_alpha\n_beta\n").unwrap();
    success(order().args(["--strict", "base.dylib", "profile", "-o", "order"]));
    assert_eq!(
        fs::read_to_string(dir.join("order")).unwrap(),
        "_gamma\n_alpha\n_beta\n"
    );
    success(link().args(["-Wl,-order_file,order", "-o", "sorted.dylib"]));
    let report = success(order().args(["--verify", "sorted.dylib", "order"]));
    assert!(report.contains("placed=3 missing=0 pages=1"), "{report}");

    fs::write(dir.join("profile"), "_gamma\n_beta\n").unwrap();
    assert!(!order()
        .args(["--verify", "sorted.dylib", "profile"])
        .output()
        .unwrap()
        .status
        .success());
    fs::write(dir.join("profile"), "_missing\n").unwrap();
    let output = order()
        .args(["--strict", "base.dylib", "profile"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("_missing"));
}
