//! Windows behaviour that follows Node: verbatim paths and reparse points.
#![cfg(windows)]
mod common;

use common::folder;
use pruv_fs::*;
use std::io::Read;

fn put(path: &str, bytes: &[u8]) {
    let mut err = -1;
    let mut file = create_new(path, &mut err).unwrap_or_else(|| panic!("{path}: {err}"));
    write_all(&mut file, bytes, &mut err);
    assert_eq!(err, 0, "{path}");
    close_write(file, &mut err);
    assert_eq!(err, 0, "{path}");
}

fn text(path: &str) -> (i64, String) {
    let mut err = -1;
    let mut read = String::new();
    if let Some(mut file) = open_read(path, &mut err) {
        file.read_to_string(&mut read).unwrap();
    }
    (err, read)
}

fn names(path: &str) -> Vec<String> {
    let mut err = -1;
    let mut names: Vec<String> = readdir(path, &mut err).into_iter().map(|e| e.name).collect();
    assert_eq!(err, 0, "{path}");
    names.sort();
    names
}

// Win32 drops a trailing dot or space unless the path is verbatim, and reads a
// name such as `nul` as a device.
#[test]
fn names_ending_in_a_dot_or_a_space_are_kept() {
    let (dir, at) = folder("dots");
    let mut err = -1;
    for name in ["plain", "dot.", "space "] {
        mkdir(&at(name), false, &mut err);
        assert_eq!(err, 0, "{name:?}");
    }
    assert_eq!(names(&at("")), ["dot.", "plain", "space "]);
    put(&at("nul"), b"file");
    assert_eq!(text(&at("nul")), (0, "file".to_owned()));
    unlink(&at("nul"), &mut err);
    assert_eq!((err, names(&at(""))), (0, vec!["dot.".into(), "plain".into(), "space ".into()]));
    put(&at("dot.\\file."), b"dotted");
    put(&at("dot.\\file"), b"plain");
    assert_eq!(names(&at("dot.")), ["file", "file."]);
    assert_eq!(text(&at("dot.\\file.")), (0, "dotted".to_owned()));
    assert_eq!(lstat(&at("dot.\\file."), &mut err).unwrap().size, 6);
    // Neither result carries the prefix.
    assert_eq!(realpath(&at("dot.\\file."), &mut err), at("dot.\\file."));
    let file = open_read(&at("dot.\\file."), &mut err).unwrap();
    assert_eq!(opened_path(&file, &mut err), at("dot.\\file."));
    drop(file);
    // Removing "space " must leave "space" alone.
    mkdir(&at("space"), false, &mut err);
    assert_eq!(err, 0);
    remove_tree(&at("space "), false, &mut err);
    assert_eq!((err, names(&at(""))), (0, vec!["dot.".into(), "plain".into(), "space".into()]));
    unlink(&at("dot.\\file."), &mut err);
    assert_eq!((err, names(&at("dot."))), (0, vec!["file".into()]));
    remove_tree(&at(""), false, &mut err);
    assert_eq!(err, 0);
    assert!(!dir.exists());
}

#[test]
fn paths_longer_than_max_path() {
    let (dir, at) = folder("long");
    let deep = at(&vec!["d".repeat(60); 6].join("\\"));
    assert!(deep.len() > 300);
    let child = |name: &str| format!("{deep}\\{name}");
    let mut err = -1;
    mkdir(&deep, true, &mut err);
    assert_eq!(err, 0);
    put(&child("a"), b"long");
    assert_eq!(text(&child("a")), (0, "long".to_owned()));
    rename_exclusive(&child("a"), &child("b"), &mut err);
    assert_eq!(err, 0);
    rename(&child("b"), &child("c"), &mut err);
    assert_eq!(err, 0);
    put(&child("d"), b"old");
    rename_replace(&child("c"), &child("d"), &mut err);
    assert_eq!(err, 0);
    hardlink(&child("d"), &child("e"), &mut err);
    assert_eq!(err, 0);
    set_mtime(&child("e"), 1_000_000, &mut err);
    assert_eq!(lstat(&child("e"), &mut err).unwrap().mtime_ms, 1_000_000.0);
    chmod(&child("e"), 0o400, &mut err);
    assert!(!access(&child("e"), 2, &mut err));
    chmod(&child("e"), 0o600, &mut err);
    assert!(access(&child("e"), 2, &mut err));
    copy_exclusive(&child("e"), &child("f"), &mut err);
    assert_eq!(err, 0);
    clone_file(&child("e"), &child("cloned"), &mut err);
    assert_eq!(err, 0);
    assert_eq!(text(&child("cloned")), (0, "long".to_owned()));
    unlink(&child("cloned"), &mut err);
    let flag = new_cancel(-1);
    let (mut limited, mut ends) = (-1, Vec::new());
    let bounded = readdir_bounded(&deep, 100, 60_000, &flag, &mut limited, &mut err);
    assert_eq!((err, limited, bounded.len()), (0, 0, 3));
    let listed = readdir_many(format!("{deep}\0").as_bytes(), 1, &flag, &mut ends, &mut err);
    assert_eq!((err, listed.len(), ends), (0, 3, vec![3, 0]));
    sync_dir(&deep, &mut err);
    assert_eq!(err, 0);
    assert!(statfs_free(&deep, &mut err) > 0);
    assert_eq!(realpath(&child("f"), &mut err), child("f"));
    assert_eq!(names(&deep), ["d", "e", "f"]);
    mkdir_mode(&child("g"), false, 0o700, &mut err);
    assert!(rmdir_if_empty(&child("g"), &mut err), "{err}");
    unlink(&child("f"), &mut err);
    assert_eq!(err, 0);
    remove_tree(&at(""), false, &mut err);
    assert_eq!(err, 0);
    assert!(!dir.exists());
}

// Node's symlink: an absolute target is namespaced, a relative one gets
// backslashes, and readlink shows neither prefix.
#[test]
fn symlink_targets() {
    let (dir, at) = folder("links");
    let mut err = -1;
    let long = at(&["t".repeat(120), "u".repeat(120), "v.".to_owned()].join("\\"));
    mkdir(&long, true, &mut err);
    assert_eq!(err, 0);
    put(&format!("{long}\\file"), b"target");
    symlink(&long, &at("absolute"), true, &mut err);
    if err != 0 && last_os_error() == 1314 {
        return; // no right to create links
    }
    assert_eq!(err, 0);
    assert_eq!(readlink(&at("absolute"), &mut err), long);
    assert_eq!(text(&at("absolute\\file")), (0, "target".to_owned()));
    symlink("./absolute/file", &at("relative"), false, &mut err);
    assert_eq!(err, 0);
    assert_eq!(readlink(&at("relative"), &mut err), ".\\absolute\\file");
    assert_eq!(std::fs::read(dir.join("relative")).unwrap(), b"target");
    assert_eq!(text(&at("relative")), (IS_LINK, String::new()));
    remove_tree(&at(""), false, &mut err);
    assert_eq!(err, 0);
}

// A junction is a link to `open_read` and a folder to `open_read_follow`.
#[test]
fn junctions_are_followed_only_by_the_follow_open() {
    let (dir, at) = folder("junction");
    let mut err = -1;
    mkdir(&at("target"), false, &mut err);
    put(&at("target\\file"), b"through");
    let made = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J", &at("junction"), &at("target")])
        .stdout(std::process::Stdio::null())
        .status();
    assert!(made.unwrap().success());
    assert!(open_read(&at("junction"), &mut err).is_none());
    assert_eq!(err, IS_LINK);
    let file = open_read_follow(&at("junction"), &mut err).unwrap();
    assert_eq!(stat(&file, &mut err).unwrap().kind, DIRECTORY);
    drop(file);
    let mut through = String::new();
    let mut file = open_read_follow(&at("junction\\file"), &mut err).unwrap();
    file.read_to_string(&mut through).unwrap();
    assert_eq!(through, "through");
    drop(file);
    // Node reports both as ENOENT; neither is a missing path to `open_read_follow`.
    symlink(&at("target\\file"), &at("wrong hint"), true, &mut err);
    if err != 0 {
        assert_eq!(last_os_error(), 1314); // no right to create links
    } else {
        assert!(open_read_follow(&at("wrong hint"), &mut err).is_none());
        assert_eq!((err, last_os_error()), (READ_FAILED, 267));
    }
    assert!(open_read_follow(&at("a<b"), &mut err).is_none());
    assert_eq!((err, last_os_error()), (READ_FAILED, 123));
    let flag = new_cancel(-1);
    let scope = enter_cancel(&flag);
    flag.cancel();
    assert!(open_read_follow(&at("target\\file"), &mut err).is_none());
    assert_eq!(err, CANCELLED);
    leave_cancel(scope);
    remove_tree(&at("target"), false, &mut err);
    assert!(open_read_follow(&at("junction"), &mut err).is_none());
    assert_eq!(err, NOT_FOUND);
    remove_tree(&at(""), false, &mut err);
    assert_eq!(err, 0);
    assert!(!dir.exists());
}

// The by-name query used to cut a path at its first NUL.
#[test]
fn a_nul_is_refused() {
    let (_dir, at) = folder("nul");
    let mut err = -1;
    put(&at("name"), b"x");
    for path in [at("name\0more"), at("name\0\\..\\name")] {
        assert!(lstat(&path, &mut err).is_none(), "{path:?}");
        assert_eq!(err, READ_FAILED);
        assert!(open_read(&path, &mut err).is_none());
    }
    remove_tree(&at(""), false, &mut err);
}

// A reparse point that no file system filter serves cannot be read, as in Node.
// Reading the entry itself would return the data stored behind the tag.
#[test]
fn a_foreign_reparse_file_is_read_through_the_filters() {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::{
        Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT,
        System::{Ioctl::FSCTL_SET_REPARSE_POINT, IO::DeviceIoControl},
    };
    let (_dir, at) = folder("reparse");
    let mut err = -1;
    let path = at("tagged");
    put(&path, b"behind the tag");
    // REPARSE_GUID_DATA_BUFFER with a tag outside the Microsoft range.
    let mut buffer = Vec::new();
    buffer.extend_from_slice(&0x0000_0100u32.to_le_bytes());
    buffer.extend_from_slice(&[4, 0, 0, 0]);
    buffer.extend_from_slice(&[0x5a; 16]);
    buffer.extend_from_slice(b"data");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&path)
        .unwrap();
    let mut size = 0u32;
    // SAFETY: the handle is live and the buffer holds the length passed.
    let set = unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            FSCTL_SET_REPARSE_POINT,
            buffer.as_ptr().cast(),
            buffer.len() as u32,
            std::ptr::null_mut(),
            0,
            &mut size,
            std::ptr::null_mut(),
        )
    };
    assert_ne!(set, 0, "{}", std::io::Error::last_os_error());
    drop(file);
    assert_eq!(lstat(&path, &mut err).unwrap().kind, FILE);
    assert!(open_read(&path, &mut err).is_none());
    // ERROR_CANT_ACCESS_FILE: the second open went to the filters.
    assert_eq!((err, last_os_error()), (READ_FAILED, 1920));
    assert!(open_read_follow(&path, &mut err).is_none());
    assert_eq!((err, last_os_error()), (READ_FAILED, 1920));
    unlink(&path, &mut err);
    assert_eq!(err, 0);
    remove_tree(&at(""), false, &mut err);
}
