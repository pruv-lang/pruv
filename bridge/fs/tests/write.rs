//! `write_at` and `set_mtime`: what every platform does.
mod common;
use common::folder;
use pruv_fs::*;
use std::fs;

fn info(path: &str) -> Info {
    let mut err = -1;
    let info = lstat(path, &mut err);
    assert_eq!(err, 0, "{path}");
    info.unwrap()
}

/// A header placeholder, the body, then the header again at offset 0.
#[test]
fn write_at_keeps_the_write_position() {
    let (dir, path) = folder("write_at");
    let mut err = -1;
    let mut file = create_new(&path("f"), &mut err).unwrap();
    write_all(&mut file, b"????", &mut err);
    write_all(&mut file, b"body", &mut err);
    write_at(&mut file, 0, b"HEAD", &mut err);
    assert_eq!(err, 0);
    write_all(&mut file, b"-more", &mut err);
    assert_eq!(err, 0);
    assert_eq!(fs::read(path("f")).unwrap(), b"HEADbody-more");

    // Across the end: the file grows and the next write_all still continues at 13.
    write_at(&mut file, 11, b"1234", &mut err);
    assert_eq!(err, 0);
    assert_eq!(fs::read(path("f")).unwrap(), b"HEADbody-mo1234");
    write_all(&mut file, b"z", &mut err);
    assert_eq!(fs::read(path("f")).unwrap(), b"HEADbody-mo12z4");
    close_write(file, &mut err);
    assert_eq!(err, 0);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn write_at_past_the_end() {
    let (dir, path) = folder("write_past");
    let mut err = -1;
    let mut file = create_new(&path("f"), &mut err).unwrap();
    write_all(&mut file, b"ab", &mut err);

    // An empty slice writes nothing, so the file does not grow.
    write_at(&mut file, 100, b"", &mut err);
    assert_eq!(err, 0);
    assert_eq!(fs::read(path("f")).unwrap(), b"ab");

    write_at(&mut file, 70_000, b"end", &mut err);
    assert_eq!(err, 0);
    let mut expected = vec![0; 70_003];
    expected[..2].copy_from_slice(b"ab");
    expected[70_000..].copy_from_slice(b"end");
    assert_eq!(fs::read(path("f")).unwrap(), expected);
    write_all(&mut file, b"cd", &mut err);
    assert_eq!(err, 0);
    expected[2..4].copy_from_slice(b"cd");
    assert_eq!(fs::read(path("f")).unwrap(), expected);

    write_at(&mut file, -1, b"x", &mut err);
    assert_eq!((err, last_os_error()), (2, 0));
    // No file system holds a byte at i64::MAX; the position survives the failure.
    write_at(&mut file, i64::MAX, b"x", &mut err);
    assert_eq!(err, 2);
    write_all(&mut file, b"ef", &mut err);
    assert_eq!(err, 0);
    expected[4..6].copy_from_slice(b"ef");
    assert_eq!(fs::read(path("f")).unwrap(), expected);
    close_write(file, &mut err);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn set_mtime_sets_milliseconds() {
    let (dir, path) = folder("mtime");
    let mut err = -1;
    fs::write(path("f"), b"x").unwrap();
    fs::create_dir(path("d")).unwrap();
    // The last value is the largest one accepted: `mtime_ns` still holds it.
    for name in ["f", "d"] {
        for ms in [1_234_567_890_123, 0, 999, 9_223_372_036_854] {
            let before = info(&path(name)).atime_ns;
            set_mtime(&path(name), ms, &mut err);
            assert_eq!(err, 0, "{name} {ms}");
            let after = info(&path(name));
            assert_eq!(after.mtime_ns, ms * 1_000_000, "{name} {ms}");
            assert_eq!(after.atime_ns, before, "{name} {ms}");
        }
    }
    for ms in [-1, 9_223_372_036_855, i64::MIN, i64::MAX] {
        set_mtime(&path("f"), ms, &mut err);
        assert_eq!((err, last_os_error()), (2, 0), "{ms}");
    }
    set_mtime(&path("missing"), 1, &mut err);
    assert_eq!(err, 1);

    // A read-only file takes a time too.
    chmod(&path("f"), 0o444, &mut err);
    assert_eq!(err, 0);
    set_mtime(&path("f"), 5_000, &mut err);
    assert_eq!(err, 0);
    assert_eq!(info(&path("f")).mtime_ns, 5_000_000_000);
    chmod(&path("f"), 0o644, &mut err);
    fs::remove_dir_all(dir).unwrap();
}

/// The link's own time changes, never the target's. A missing target is fine.
#[test]
fn set_mtime_does_not_follow_a_link() {
    let (dir, path) = folder("mtime_link");
    let mut err = -1;
    fs::write(path("target"), b"x").unwrap();
    set_mtime(&path("target"), 1_000_000, &mut err);
    assert_eq!(err, 0);
    for (name, target) in [("link", "target"), ("dangling", "absent")] {
        symlink(&path(target), &path(name), false, &mut err);
        assert_eq!(err, 0);
        set_mtime(&path(name), 2_000_000, &mut err);
        assert_eq!(err, 0, "{name}");
        assert_eq!(info(&path(name)).kind, LINK);
        assert_eq!(info(&path(name)).mtime_ns, 2_000_000_000_000);
    }
    assert_eq!(info(&path("target")).mtime_ns, 1_000_000_000_000);

    // A trailing separator still names the link, as for lstat.
    fs::create_dir(path("folder")).unwrap();
    set_mtime(&path("folder"), 3_000_000, &mut err);
    symlink(&path("folder"), &path("redirect"), true, &mut err);
    assert_eq!(err, 0);
    let slashed = path("redirect") + std::path::MAIN_SEPARATOR_STR;
    set_mtime(&slashed, 4_000_000, &mut err);
    assert_eq!(err, 0);
    assert_eq!(info(&path("redirect")).mtime_ns, 4_000_000_000_000);
    assert_eq!(info(&path("folder")).mtime_ns, 3_000_000_000_000);
    fs::remove_dir_all(dir).unwrap();
}

/// An existing file is emptied and keeps its mode and identity; an open that
/// fails gives the OS error number.
#[test]
fn create_truncate_overwrites_in_place() {
    let (dir, path) = folder("write_truncate");
    let mut err = -1;
    let mut file = create_truncate_mode(&path("f"), 0o600, &mut err).unwrap();
    write_all(&mut file, b"first version", &mut err);
    close_write(file, &mut err);
    assert_eq!(err, 0);
    chmod(&path("f"), 0o640, &mut err);
    let before = info(&path("f"));

    let mut file = create_truncate_mode(&path("f"), 0o600, &mut err).unwrap();
    write_all(&mut file, b"two", &mut err);
    close_write(file, &mut err);
    assert_eq!(err, 0);
    assert_eq!(fs::read(path("f")).unwrap(), b"two");
    let after = info(&path("f"));
    assert!(same_file(&before, &after));
    assert_eq!(before.mode, after.mode);

    assert!(create_truncate_mode(&path("missing/f"), 0o600, &mut err).is_none());
    assert_eq!(err, 1);
    assert_ne!(last_os_error(), 0);
    // A directory: EISDIR on Unix, ERROR_ACCESS_DENIED on Windows.
    fs::create_dir(path("d")).unwrap();
    assert!(create_truncate_mode(&path("d"), 0o600, &mut err).is_none());
    assert_eq!(err, 2);
    assert_eq!(last_os_error(), if cfg!(windows) { 5 } else { 21 });
    assert!(create_truncate_mode(&path("f"), 0o10000, &mut err).is_none());
    assert_eq!((err, last_os_error()), (2, 0));
    assert_eq!(fs::read(path("f")).unwrap(), b"two");
    fs::remove_dir_all(dir).unwrap();
}

/// Every write of an append handle goes to the end the file has then, also after
/// another handle grew it; `write_at` is refused and writes nothing.
#[test]
fn create_append_writes_at_the_end() {
    let (dir, path) = folder("write_append");
    let mut err = -1;
    let mut file = create_append_mode(&path("f"), 0o600, &mut err).unwrap();
    assert_eq!(err, 0);
    write_all(&mut file, b"one", &mut err);
    close_write(file, &mut err);
    assert_eq!(err, 0);
    #[cfg(unix)]
    assert_eq!(info(&path("f")).mode & 0o7777 & !0o600, 0);
    chmod(&path("f"), 0o640, &mut err);
    let before = info(&path("f"));

    let mut first = create_append_mode(&path("f"), 0o600, &mut err).unwrap();
    let mut second = create_append_mode(&path("f"), 0o600, &mut err).unwrap();
    write_all(&mut first, b"two", &mut err);
    write_all(&mut second, b"three", &mut err);
    write_all(&mut first, b"four", &mut err);
    assert_eq!(err, 0);
    for bytes in [b"X".as_slice(), b""] {
        write_at(&mut first, 0, bytes, &mut err);
        assert_eq!((err, last_os_error()), (2, 0));
    }
    sync_file(&mut first, &mut err);
    assert_eq!(err, 0);
    close_write(first, &mut err);
    close_write(second, &mut err);
    assert_eq!(err, 0);
    assert_eq!(fs::read(path("f")).unwrap(), b"onetwothreefour");

    // A copy goes to the end as well.
    fs::write(path("src"), b"five").unwrap();
    let mut input = fs::File::open(path("src")).unwrap();
    let mut dest = create_append_mode(&path("f"), 0o600, &mut err).unwrap();
    copy_stream(&mut input, &mut dest, &new_cancel(-1), &mut err);
    assert_eq!(err, 0);
    close_write(dest, &mut err);
    assert_eq!(fs::read(path("f")).unwrap(), b"onetwothreefourfive");
    let after = info(&path("f"));
    assert!(same_file(&before, &after));
    assert_eq!(before.mode, after.mode);

    assert!(create_append_mode(&path("missing/f"), 0o600, &mut err).is_none());
    assert_eq!(err, 1);
    assert_ne!(last_os_error(), 0);
    fs::create_dir(path("d")).unwrap();
    assert!(create_append_mode(&path("d"), 0o600, &mut err).is_none());
    assert_eq!(err, 2);
    assert_eq!(last_os_error(), if cfg!(windows) { 5 } else { 21 });
    assert!(create_append_mode(&path("f"), 0o10000, &mut err).is_none());
    assert_eq!((err, last_os_error()), (2, 0));
    // A final link is followed, as the sibling open does.
    #[cfg(unix)]
    {
        symlink(&path("f"), &path("link"), false, &mut err);
        let mut file = create_append_mode(&path("link"), 0o600, &mut err).unwrap();
        write_all(&mut file, b"!", &mut err);
        close_write(file, &mut err);
        assert_eq!(err, 0);
        assert_eq!(fs::read(path("f")).unwrap(), b"onetwothreefourfive!");
    }
    fs::remove_dir_all(dir).unwrap();
}
