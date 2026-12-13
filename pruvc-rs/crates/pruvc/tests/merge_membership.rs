//! The same merge must prove sorted runs and element membership together.
#![cfg(feature = "llvm")]

#[test]
fn merge_preserves_membership_and_order_together() {
    let dir = tempfile::tempdir().unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_pruvc"))
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/merge_membership.pruv"))
        .args(["--backend", "rust", "-o"])
        .arg(dir.path().join("merge.rs"))
        .output().unwrap();
    assert!(output.status.success(), "{}{}", String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr));
}
