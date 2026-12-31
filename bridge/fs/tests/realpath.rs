//! `realpath_spelled`: the paths Node's `fs.realpathSync` returns.
mod common;
use common::folder;
use pruv_fs::*;
use std::fs;
use std::path::MAIN_SEPARATOR_STR;

/// False when Windows gives no right to create links.
fn link(target: &str, at: &str, directory: bool) -> bool {
    let mut err = -1;
    symlink(
        &target.replace('/', MAIN_SEPARATOR_STR),
        at,
        directory,
        &mut err,
    );
    if cfg!(windows) && err != 0 && last_os_error() == 1314 {
        return false;
    }
    assert_eq!(err, 0, "{at} -> {target}");
    true
}

fn found(path: &str) -> String {
    let mut err = -1;
    let out = realpath_spelled(path, &mut err);
    assert_eq!(err, 0, "{path}");
    out
}

fn failed(path: &str) -> i64 {
    let mut err = -1;
    assert_eq!(realpath_spelled(path, &mut err), "", "{path}");
    err
}

#[test]
fn links_are_replaced_and_spelling_is_kept() {
    let (dir, base) = folder("spelled");
    let at = |name: &str| base(&name.replace('/', MAIN_SEPARATOR_STR));
    fs::create_dir(at("Data")).unwrap();
    fs::create_dir(at("Data/sub")).unwrap();
    fs::write(at("Data/f"), b"x").unwrap();

    assert_eq!(found(&at("Data/f")), at("Data/f"));
    assert_eq!(found(&at("Data//./sub/../f")), at("Data/f"));
    assert_eq!(found(&format!("{}/", at("Data"))), at("Data"));
    assert_eq!(
        found(""),
        found(std::env::current_dir().unwrap().to_str().unwrap())
    );
    assert_eq!(failed(&at("missing")), NOT_FOUND);
    assert_eq!(
        failed(&at("Data/f/child")),
        if cfg!(windows) {
            NOT_FOUND
        } else {
            READ_FAILED
        }
    );
    assert_eq!(failed("a\0b"), READ_FAILED);
    assert_eq!(last_os_error(), 0);

    if !link("Data", &at("Lnk"), true) {
        fs::remove_dir_all(dir).unwrap();
        return;
    }
    assert!(link(&at("Data"), &at("absolute"), true));
    assert!(link("Lnk", &at("chain"), true));
    assert!(link("../f", &at("Data/sub/up"), false));
    assert!(link("gone", &at("dangling"), false));
    assert!(link("cycle", &at("cycle"), false));
    for name in [
        "Lnk/f",
        "absolute/f",
        "chain/f",
        "Data/sub/up",
        "Lnk/sub/up",
    ] {
        assert_eq!(found(&at(name)), at("Data/f"), "{name}");
    }
    assert_eq!(found(&at("chain")), at("Data"));
    assert_eq!(failed(&at("dangling")), NOT_FOUND);
    assert_eq!(failed(&at("cycle")), READ_FAILED);
    assert_eq!(failed(&at("cycle/f")), READ_FAILED);

    // A file system that folds case: the caller's letters stay, a target keeps its own.
    let mut err = -1;
    if lstat(&at("data"), &mut err).is_some() {
        assert_eq!(found(&at("data/F")), at("data/F"));
        assert_eq!(found(&at("LNK/F")), at("Data/F"));
        assert!(link("../DATA/F", &at("Data/other"), false));
        assert_eq!(found(&at("data/other")), at("DATA/F"));
        assert_eq!(realpath(&at("data/F"), &mut err), at("Data/f"));
    }
    fs::remove_dir_all(dir).unwrap();
}

// The file system follows "s/.." through s, the text does not: the link leads back to
// itself as text although stat finds a file. Node loops here; the walk gives up.
#[cfg(unix)]
#[test]
fn a_cycle_only_in_the_text_ends() {
    let (dir, at) = folder("textcycle");
    fs::create_dir_all(at("other/sub")).unwrap();
    fs::write(at("other/l"), b"x").unwrap();
    assert!(link("other/sub", &at("s"), true));
    assert!(link("s/../l", &at("l"), false));
    let mut err = -1;
    assert!(access(&at("l"), 0, &mut err));
    assert_eq!(failed(&at("l")), READ_FAILED);
    assert_eq!(last_os_error(), 0);
    fs::remove_dir_all(dir).unwrap();
}
