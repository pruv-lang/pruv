#![cfg(any(target_os = "macos", all(target_os = "linux", target_arch = "x86_64")))]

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

#[cfg(target_os = "macos")]
#[test]
fn relink_same_object() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(
        dir.join("lib.rs"),
        r#"
        // Suppress Darwin's leading underscore to exercise the actual ELF trigger.
        #[export_name = "\u{1}napi_register_module_v1"]
        pub extern "C" fn init() -> u32 { 4 }
        #[no_mangle] pub extern "C" fn alpha() -> u32 { 1 }
        #[inline(never)] #[no_mangle] pub extern "C" fn beta() -> u32 { 2 }
        #[no_mangle] pub extern "C" fn gamma() -> u32 { beta() }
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
    // Mach-O keeps just the root unless expansion is requested.
    fs::write(dir.join("profile"), "_gamma\n").unwrap();
    assert_eq!(success(order().args(["base.dylib", "profile"])), "_gamma\n");
    assert_eq!(
        success(order().args(["--no-callees", "base.dylib", "profile"])),
        "_gamma\n"
    );
    assert_eq!(
        success(order().args(["--callees", "base.dylib", "profile"])),
        "_gamma\n_beta\n"
    );
    assert_eq!(
        order()
            .args(["--callees", "--no-callees", "base.dylib", "profile"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
    fs::write(dir.join("profile"), "_gamma\n_alpha\n_beta\n").unwrap();
    let object = order().args(["lib.o", "profile"]).output().unwrap();
    assert_eq!(object.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&object.stderr).contains("linked Mach-O"));
    success(order().args(["--strict", "base.dylib", "profile", "-o", "order"]));
    assert_eq!(
        fs::read_to_string(dir.join("order")).unwrap(),
        "_gamma\n_alpha\n_beta\n"
    );
    success(link().args(["-Wl,-order_file,order", "-o", "sorted.dylib"]));
    let report = success(order().args(["--verify", "sorted.dylib", "order"]));
    assert!(report.contains("placed=3 missing=0 pages=1"), "{report}");
    assert!(!report.contains("callees="), "{report}");
    let expanded = success(order().args(["--verify", "--callees", "sorted.dylib", "order"]));
    assert!(
        expanded.contains("callees=1 callees_placed=1"),
        "{expanded}"
    );

    for empty in ["", "  # comment only", "_missing"] {
        fs::write(dir.join("profile"), empty).unwrap();
        let failed = order()
            .args(["base.dylib", "profile", "-o", "order"])
            .output()
            .unwrap();
        assert_eq!(failed.status.code(), Some(2));
        assert_eq!(
            fs::read_to_string(dir.join("order")).unwrap(),
            "_gamma\n_alpha\n_beta\n"
        );
    }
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

#[cfg(target_os = "linux")]
#[test]
fn elf_direct_calls_and_relink() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    // Local, independently movable functions with fixed call sites. The
    // undefined import and the object in .text are not ordered functions.
    fs::write(
        dir.join("calls.s"),
        r#"
        .section .text.leaf,"ax",@progbits
        .type grow_one,@function
        grow_one: ret
        .size grow_one, .-grow_one
        # Bytes after the return are data, not a call from grow_one.
        call decoy
        .section .text.decoy,"ax",@progbits
        .type decoy,@function
        decoy: ret
        .size decoy, .-decoy
        .section .text.mid,"ax",@progbits
        .type ps_rows,@function
        ps_rows: call grow_one
                 ret
        .size ps_rows, .-ps_rows
        .section .text.root,"ax",@progbits
        .type _ZN3app4root17h1234567890abcdefE,@function
        _ZN3app4root17h1234567890abcdefE:
            call ps_rows
            call grow_one
            call external@PLT
            ret
        .size _ZN3app4root17h1234567890abcdefE, .-_ZN3app4root17h1234567890abcdefE
        .section .text.data,"ax",@progbits
        .type value,@object
        value: .long 42
    "#,
    )
    .unwrap();
    success(
        Command::new("cc")
            .current_dir(dir)
            .args(["-c", "calls.s", "-o", "calls.o"]),
    );
    let lib = success(Command::new("rustc").args(["--print", "target-libdir"]));
    let lld = std::path::Path::new(lib.trim())
        .parent()
        .unwrap()
        .join("bin/rust-lld");
    let link = || {
        let mut cmd = Command::new(&lld);
        cmd.current_dir(dir)
            .args(["-flavor", "gnu", "-shared", "calls.o"]);
        cmd
    };
    let tool = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_pruv-order"));
        cmd.current_dir(dir);
        cmd
    };
    success(link().args(["-o", "base.so"]));
    fs::write(dir.join("entries"), "_ZN3app4root17hfedcba9876543210E\n").unwrap();
    let root = "_ZN3app4root17h1234567890abcdefE\n";
    assert_eq!(
        success(tool().args(["--no-callees", "base.so", "entries"])),
        root
    );
    // ELF expands the root by default, just as with explicit --callees.
    success(tool().args(["--strict", "base.so", "entries", "-o", "order"]));
    assert_eq!(
        success(tool().args(["--callees", "base.so", "entries"])),
        fs::read_to_string(dir.join("order")).unwrap()
    );
    assert_eq!(
        fs::read_to_string(dir.join("order")).unwrap(),
        format!("{root}ps_rows\ngrow_one\n")
    );
    success(link().args(["--symbol-ordering-file=order", "-o", "sorted.so"]));
    let report = success(tool().args(["--verify", "sorted.so", "order"]));
    assert!(report.contains("placed=3 missing=0"), "{report}");
    let limited = success(tool().args(["--no-callees", "--verify", "sorted.so", "order"]));
    assert!(!limited.contains("callees="), "{limited}");
    assert!(
        report.contains("callees=2 callees_placed=2 callees_unordered=0"),
        "{report}"
    );
    fs::write(dir.join("entries"), "grow_one\ndecoy\n").unwrap();
    let gap = tool()
        .args(["--verify", "base.so", "entries"])
        .output()
        .unwrap();
    assert_eq!(gap.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&gap.stderr).contains("gap"));
    fs::write(dir.join("entries"), "value\nexternal\n").unwrap();
    let output = tool()
        .args(["--strict", "base.so", "entries"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("2 unmatched"));
    // Add registration and indirect roots only after testing the plain ELF path.
    fs::write(
        dir.join("addon.s"),
        r#"
        .section .text.init,"ax",@progbits
        .type napi_register_module_v1,@function
        napi_register_module_v1: ret
        .size napi_register_module_v1, .-napi_register_module_v1
        .section .text.ctor,"ax",@progbits
        .type _ZN3app18__CTOR_PRIVATE_REF4ctor17h1234567890abcdefE,@function
        _ZN3app18__CTOR_PRIVATE_REF4ctor17h1234567890abcdefE: ret
        .size _ZN3app18__CTOR_PRIVATE_REF4ctor17h1234567890abcdefE, 1
        .section .text.wake,"ax",@progbits
        .type _ZN3app9pruv_node7reactor4wake17h1234567890abcdefE,@function
        _ZN3app9pruv_node7reactor4wake17h1234567890abcdefE: ret
        .size _ZN3app9pruv_node7reactor4wake17h1234567890abcdefE, 1
    "#,
    )
    .unwrap();
    success(
        Command::new("cc")
            .current_dir(dir)
            .args(["-c", "addon.s", "-o", "addon.o"]),
    );
    success(link().args(["addon.o", "-o", "addon.so"]));
    // grow_one has embedded data after its return and cannot precede wake.
    fs::write(dir.join("entries"), "decoy\n").unwrap();
    success(tool().args(["addon.so", "entries", "-o", "automatic"]));
    let automatic = fs::read_to_string(dir.join("automatic")).unwrap();
    assert_eq!(
        automatic.lines().collect::<Vec<_>>(),
        [
            "napi_register_module_v1",
            "_ZN3app18__CTOR_PRIVATE_REF4ctor17h1234567890abcdefE",
            "decoy",
            "_ZN3app9pruv_node7reactor4wake17h1234567890abcdefE"
        ]
    );
    success(link().args([
        "addon.o",
        "--symbol-ordering-file=automatic",
        "-o",
        "ordered.so",
    ]));
    let report = success(tool().args(["--verify", "ordered.so", "automatic"]));
    assert!(report.contains("placed=4 missing=0"), "{report}");
}
