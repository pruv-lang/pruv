//! `open_update`, `pread_into_write`, `stat_write`, `set_len` and `statfs_type`.
mod common;
use common::folder;
use pruv_fs::*;

fn content(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap()
}

#[test]
fn an_existing_file_is_read_cut_and_written() {
    let (dir, at) = folder("update");
    let mut err = -1;
    assert!(open_update(&at("missing"), &mut err).is_none());
    assert_eq!(err, NOT_FOUND);
    assert!(!dir.join("missing").exists());

    std::fs::write(at("file"), b"0123456789").unwrap();
    let mut file = open_update(&at("file"), &mut err).unwrap();
    assert_eq!(err, 0);
    assert_eq!(content(&at("file")), b"0123456789");
    assert_eq!(stat_write(&file, &mut err).unwrap().size, 10);
    let mut buf = [0u8; 4];
    assert_eq!(pread_into_write(&mut file, 3, &mut buf, 4, &mut err), 4);
    assert_eq!((err, &buf), (0, b"3456"));
    set_len(&mut file, 4, &mut err);
    assert_eq!(err, 0);
    assert_eq!(content(&at("file")), b"0123");
    // the position is still the start
    write_all(&mut file, b"ab", &mut err);
    assert_eq!(content(&at("file")), b"ab23");
    write_at(&mut file, 4, b"xy", &mut err);
    assert_eq!(content(&at("file")), b"ab23xy");
    set_len(&mut file, 8, &mut err);
    assert_eq!(err, 0);
    assert_eq!(content(&at("file")), b"ab23xy\0\0");
    set_len(&mut file, -1, &mut err);
    assert_eq!(err, READ_FAILED);
    assert_eq!(content(&at("file")).len(), 8);
    close_write(file, &mut err);
    assert_eq!(err, 0);

    // an append handle cannot be cut, and a write handle cannot read
    let mut append = create_append_mode(&at("file"), 0o600, &mut err).unwrap();
    set_len(&mut append, 0, &mut err);
    assert_eq!(err, READ_FAILED);
    assert_eq!(content(&at("file")).len(), 8);
    let mut fresh = create_new(&at("fresh"), &mut err).unwrap();
    assert_eq!(pread_into_write(&mut fresh, 0, &mut buf, 1, &mut err), 0);
    assert_eq!(err, READ_FAILED);
    set_len(&mut fresh, 3, &mut err);
    assert_eq!(err, 0);
    assert_eq!(content(&at("fresh")), [0; 3]);
    drop((append, fresh));

    mkdir(&at("sub"), false, &mut err);
    assert!(open_update(&at("sub"), &mut err).is_none());
    assert_eq!(err, READ_FAILED);

    // a final link is refused and its target left alone
    symlink(&at("file"), &at("link"), false, &mut err);
    if !(cfg!(windows) && err != 0 && last_os_error() == 1314) {
        assert_eq!(err, 0);
        assert!(open_update(&at("link"), &mut err).is_none());
        assert_eq!(err, IS_LINK);
        assert_eq!(content(&at("file")).len(), 8);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_file_system_type_is_named() {
    let (dir, at) = folder("fstype");
    std::fs::write(at("file"), b"x").unwrap();
    let mut err = -1;
    let of_folder = statfs_type(dir.to_str().unwrap(), &mut err);
    assert_eq!(err, 0);
    assert!(!of_folder.is_empty());
    assert_eq!(statfs_type(&at("file"), &mut err), of_folder);
    // what the system's own tool says
    #[cfg(target_os = "linux")]
    {
        let out = std::process::Command::new("stat")
            .args(["-f", "-c", "%T"])
            .arg(dir.as_os_str())
            .output()
            .unwrap();
        let tool = String::from_utf8(out.stdout).unwrap();
        assert_eq!(of_folder, tool.trim(), "the names of stat(1)");
    }
    #[cfg(target_os = "macos")]
    assert!(["apfs", "hfs"].contains(&of_folder.as_str()), "{of_folder}");
    assert_eq!(statfs_type(&at("missing"), &mut err), "");
    assert_eq!(err, NOT_FOUND);
    std::fs::remove_dir_all(dir).unwrap();
}
