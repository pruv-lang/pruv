//! proc_read.pruv decides what a Windows live read answers, and what an event
//! loop may arm, run, close and free for a live process. The process runtime carries its
//! proved Rust, checked in as proc_read_gen.rs.

const SOURCE: &str = include_str!("../../pruv-core/src/proc_read.pruv");
const CHECKED_IN: &str = include_str!("../../pruv-core/src/proc_read_gen.rs");

/// The generated Rust, or the diagnostic.
fn compile(source: &str) -> Result<String, String> {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("proc_read.pruv");
    let output = dir.path().join("proc_read_gen.rs");
    std::fs::write(&input, source).unwrap();
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_pruvc"))
        .arg(&input)
        .args(["--emit", "rs", "-o"])
        .arg(&output)
        .output()
        .unwrap();
    if !run.status.success() {
        return Err(format!(
            "{}{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        ));
    }
    Ok(std::fs::read_to_string(output).unwrap())
}

#[test]
fn checked_in_read_rules_are_fresh() {
    let generated = compile(SOURCE).unwrap();
    assert!(
        generated == CHECKED_IN,
        "proc_read_gen.rs is stale; in pruvc-rs/crates/pruv-core/src run: \
         pruvc proc_read.pruv -o proc_read_gen.rs --emit rs"
    );
}

#[test]
fn a_wrong_read_rule_is_rejected() {
    for (right, wrong) in [
        // A cancel taken before bytes already out of the pipe would drop them.
        ("if bytes > 0 {", "if bytes > 0 && !cancel {"),
        // The exit of the leader would be reported again.
        ("if !w.told {", "if true {"),
        // An end of pipe would be reported as a cancel.
        ("if cancel {", "if cancel || over && !exited && !room {"),
        // Handles would be closed while libuv may still ask for the buffer.
        ("if h.reading {", "if h.reading && !h.busy {"),
        // The hold would be freed before the last close callback.
        (
            "return h.left == 0 && !h.reading && !h.waits && !h.busy;",
            "return h.left <= 1 && !h.reading && !h.waits && !h.busy;",
        ),
        // The hold would be freed with a step of the teardown still to do.
        (
            "return h.left == 0 && !h.reading && !h.waits && !h.busy;",
            "return h.left == 0;",
        ),
        // A callback of a hold being closed would run the read.
        ("return h.busy && !h.closing;", "return h.busy;"),
        // A read would park on a handle that watches another cancel.
        ("if !same {", "if !same && !s.armed {"),
        // A read would park on a stopped handle and never wake.
        ("if !s.armed {", "if !s.armed && !same {"),
        // A handle nobody waits on would stay armed and report again and again.
        (
            "let stop: bool = s.armed && !parked && !failed;",
            "let stop: bool = false;",
        ),
        // A handle given up would still count as held and be closed twice.
        ("s.held = false;", "s.held = held;"),
        // The hold would be freed before the handle on the exit is closed.
        ("if exit {\n    n = n + 1;", "if exit {\n    n = n + 0;"),
        ("if wake {", "if wake && out {"),
        // A stopped watch would still count as armed, and never start again.
        ("s.armed = false;\n    return 4;", "return 4;"),
    ] {
        assert!(SOURCE.contains(right), "{right}");
        let diagnostic = compile(&SOURCE.replacen(right, wrong, 1)).unwrap_err();
        assert!(diagnostic.contains("\"code\": \"ensures\""), "{diagnostic}");
    }
}
