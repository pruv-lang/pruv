//! `--foreign-checks all` runs no clause about a ghost field and lists each one as `unchecked` (R-6d-15).

use std::process::Command;

#[test]
fn ghost_clauses_are_listed_unchecked() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");
    let out = std::env::temp_dir().join(format!("pruv-ghost-{}.rs", std::process::id()));
    let mut listed = Vec::new();
    for mode in ["all", "requires"] {
        let status = Command::new(env!("CARGO_BIN_EXE_pruvc"))
            .arg(format!("{root}/tests/runtime/b16_ghost_handle.pruv"))
            .arg("-o")
            .arg(&out)
            .args(["--emit", "rs", "--foreign-checks", mode])
            .args(["--rust-extern", "sumh=adapter"])
            .status()
            .expect("run pruvc");
        assert!(status.success());
        let manifest = format!("{}.foreign.json", out.display());
        let text = std::fs::read_to_string(&manifest).expect("manifest");
        listed.push(text.matches("\"unchecked\"").count());
        std::fs::remove_file(&manifest).expect("remove manifest");
        std::fs::remove_file(&out).expect("remove output");
    }
    // begin, update and finish have ghost clauses; in requires mode no clause is checked at all
    assert_eq!(listed, [3, 0]);
}

/// A record field that only shares a ghost field's name keeps its runtime check.
#[test]
fn same_named_record_field_is_still_checked() {
    let dir = std::env::temp_dir();
    let id = std::process::id();
    let (src, out) = (
        dir.join(format!("pruv-ghost-name-{id}.pruv")),
        dir.join(format!("pruv-ghost-name-{id}.rs")),
    );
    let program = r#"trusted rust type H = "::sumh::H" ghost { fed: [u8] };
trusted rust struct R { fed: i64 } = "::sumh::R";
trusted rust fn rd(r: R) -> i64 ensures result == r.fed = "::sumh::rd";
fn f(r: R) -> i64 {
  return rd(r);
}
"#;
    std::fs::write(&src, program).expect("write source");
    let status = Command::new(env!("CARGO_BIN_EXE_pruvc"))
        .arg(&src)
        .arg("-o")
        .arg(&out)
        .args(["--emit", "rs", "--foreign-checks", "all"])
        .args(["--rust-extern", "sumh=adapter"])
        .status()
        .expect("run pruvc");
    assert!(status.success());
    let code = std::fs::read_to_string(&out).expect("output");
    assert!(code.contains("pruv_g6_ens(\"rd\""));
    for path in [&src, &out] {
        std::fs::remove_file(path).expect("remove");
    }
    std::fs::remove_file(format!("{}.foreign.json", out.display())).expect("remove manifest");
}
