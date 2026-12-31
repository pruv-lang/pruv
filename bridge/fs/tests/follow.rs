//! `open_read_follow`: links are followed, as Node's open does.
mod common;
use common::folder;
use pruv_fs::*;
use std::io::Read;

fn text(path: &str) -> (i64, String) {
    let mut err = -1;
    let mut read = String::new();
    if let Some(mut file) = open_read_follow(path, &mut err) {
        file.read_to_string(&mut read).unwrap();
    }
    (err, read)
}

/// False when Windows gives no right to create links.
fn link(target: &str, at: &str, directory: bool) -> bool {
    let mut err = -1;
    symlink(target, at, directory, &mut err);
    if cfg!(windows) && err != 0 && last_os_error() == 1314 {
        return false;
    }
    assert_eq!(err, 0, "{at} -> {target}");
    true
}

#[test]
fn final_links_are_followed() {
    let (dir, at) = folder("follow");
    let mut err = -1;
    std::fs::write(at("file"), b"target").unwrap();
    mkdir(&at("sub"), false, &mut err);
    std::fs::write(at("sub").to_owned() + "/inner", b"inner").unwrap();
    assert_eq!(text(&at("file")), (0, "target".to_owned()));
    assert_eq!(text(&at("missing")), (NOT_FOUND, String::new()));
    if !link(&at("file"), &at("one"), false) {
        std::fs::remove_dir_all(dir).unwrap();
        return;
    }
    assert!(link("one", &at("two"), false));
    assert!(link("absent", &at("dangling"), false));
    assert!(link("loop", &at("loop"), false));
    assert!(link("sub", &at("folder"), true));
    for name in ["one", "two"] {
        assert_eq!(text(&at(name)), (0, "target".to_owned()), "{name}");
        // The sibling still refuses the final link.
        assert!(open_read(&at(name), &mut err).is_none());
        assert_eq!(err, IS_LINK, "{name}");
    }
    assert_eq!(text(&at("dangling")), (NOT_FOUND, String::new()));
    assert_eq!(text(&at("loop")), (READ_FAILED, String::new()));
    let file = open_read_follow(&at("folder"), &mut err).unwrap();
    assert_eq!(stat(&file, &mut err).unwrap().kind, DIRECTORY);
    drop(file);
    let inner = at("folder") + std::path::MAIN_SEPARATOR_STR + "inner";
    assert_eq!(text(&inner), (0, "inner".to_owned()));
    // The handle is the target, so it has the identity and size of the target.
    let file = open_read_follow(&at("two"), &mut err).unwrap();
    let opened = stat(&file, &mut err).unwrap();
    assert!(same_file(&opened, &lstat(&at("file"), &mut err).unwrap()));
    assert_eq!((opened.kind, opened.size), (FILE, 6));
    drop(file);
    std::fs::remove_dir_all(dir).unwrap();
}

// Node's open would wait here for a writer; this open must return.
#[cfg(unix)]
#[test]
fn a_fifo_does_not_wait_for_a_writer() {
    let (dir, at) = folder("follow_fifo");
    let fifo = at("fifo");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    assert!(made.unwrap().success());
    assert!(link("fifo", &at("link"), false));
    // A waiting open must fail this test instead of hanging the run.
    let (send, done) = std::sync::mpsc::channel();
    let path = at("link");
    std::thread::spawn(move || send.send(text(&path)));
    let opened = done.recv_timeout(std::time::Duration::from_secs(5));
    assert_eq!(opened, Ok((0, String::new())));
    std::fs::remove_dir_all(dir).unwrap();
}
