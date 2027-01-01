use pruv_fs::*;
use std::fs;
use std::io::{Seek, SeekFrom};
use std::path::Path;

#[test]
fn read_snapshot() {
    let dir = std::env::temp_dir().join(format!("pruv_fs_{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup<'a>(&'a Path);
    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            fs::remove_dir_all(self.0).unwrap();
        }
    }
    let _cleanup = Cleanup(&dir);
    let path = dir.join("file");
    let link = dir.join("link");
    let root = dir.to_str().unwrap();
    let name = path.to_str().unwrap();
    let alias = link.to_str().unwrap();
    let mut err = -1;
    assert!(open_read(name, &mut err).is_none());
    assert_eq!(err, NOT_FOUND);
    assert!(lstat(name, &mut err).is_none());
    assert_eq!(err, NOT_FOUND);
    assert!(readdir(name, &mut err).is_empty());
    assert_eq!(err, NOT_FOUND);
    assert_eq!(realpath(name, &mut err), "");
    assert_eq!(err, NOT_FOUND);
    fs::write(&path, b"abcdef").unwrap();
    fs::create_dir(dir.join("child")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&path, &link).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(&path, &link).unwrap();
    assert_eq!(lstat(root, &mut err).unwrap().kind, DIRECTORY);
    assert!(access(alias, 0, &mut err));
    let link_info = lstat(alias, &mut err).unwrap();
    assert_eq!((link_info.kind, link_info.size), (LINK, 0));
    assert_eq!(lstat(&format!("{alias}///"), &mut err).unwrap(), link_info);
    assert_eq!(realpath(name, &mut err), realpath(alias, &mut err));
    assert_eq!(err, 0);
    assert!(open_read(alias, &mut err).is_none());
    assert_eq!(err, IS_LINK);
    let mut rows = readdir(root, &mut err);
    assert_eq!(err, 0);
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(
        rows.iter()
            .map(|e| (e.name.as_str(), e.kind))
            .collect::<Vec<_>>(),
        [("child", DIRECTORY), ("file", FILE), ("link", LINK)]
    );
    #[cfg(unix)]
    {
        let cycle = dir.join("cycle");
        std::os::unix::fs::symlink("cycle", &cycle).unwrap();
        assert!(open_read(cycle.to_str().unwrap(), &mut err).is_none());
        assert_eq!(err, IS_LINK);
        assert!(open_read(cycle.join("file").to_str().unwrap(), &mut err).is_none());
        assert_eq!(err, READ_FAILED);
    }
    let redirect = dir.join("redirect");
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.join("child"), &redirect).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(dir.join("child"), &redirect).unwrap();
    for suffix in ["", "/", "///", std::path::MAIN_SEPARATOR_STR] {
        let redirect = format!("{}{suffix}", redirect.to_str().unwrap());
        let m = lstat(&redirect, &mut err).unwrap();
        assert_eq!((m.kind, m.size), (LINK, 0));
        assert!(open_read(&redirect, &mut err).is_none());
        assert_eq!(err, IS_LINK);
    }
    let before = lstat(name, &mut err).unwrap();
    assert_eq!((before.kind, before.size), (FILE, 6));
    assert!(before.mtime_ms > 0.);
    // The test user owns the file it just made; Windows has no user ids.
    #[cfg(unix)]
    let owner = i64::from(std::os::unix::fs::MetadataExt::uid(
        &fs::metadata(&path).unwrap(),
    ));
    #[cfg(windows)]
    let owner = 0;
    assert_eq!(before.uid, owner);
    let mut f = open_read(name, &mut err).unwrap();
    assert_eq!(err, 0);
    assert_eq!(before, stat(&f, &mut err).unwrap());
    fs::rename(&path, dir.join("old")).unwrap();
    fs::write(&path, b"ghijkl").unwrap();
    let after = stat(&f, &mut err).unwrap();
    assert!(same_file(&before, &after));
    assert!(!same_file(&after, &lstat(name, &mut err).unwrap()));
    f.seek(SeekFrom::Start(1)).unwrap();
    assert_eq!(pread(&mut f, 2, 3, &mut err).unwrap(), b"cde");
    assert_eq!(pread(&mut f, 4, 8, &mut err).unwrap(), b"ef");
    assert_eq!(pread(&mut f, 1, 1, &mut err).unwrap(), b"b");
    assert!(pread(&mut f, 6, 9, &mut err).unwrap().is_empty());
    assert!(pread(&mut f, -1, 1, &mut err).is_none());
    assert_eq!(err, READ_FAILED);
    let mut buf = [b'_'; 5];
    assert_eq!(pread_into(&mut f, 1, &mut buf, 3, &mut err), 3);
    assert_eq!((&buf, err), (b"bcd__", 0));
    assert_eq!(pread_into(&mut f, 5, &mut buf, 5, &mut err), 1);
    assert_eq!((&buf, err), (b"fcd__", 0));
    for (offset, count, expected) in [
        (6, 4, 0),
        (0, 0, 0),
        (0, 6, READ_FAILED),
        (-1, 1, READ_FAILED),
        (0, -1, READ_FAILED),
    ] {
        assert_eq!(pread_into(&mut f, offset, &mut buf, count, &mut err), 0);
        assert_eq!(err, expected);
    }
    assert_eq!(f.stream_position().unwrap(), 1);
    close(f);
    // A write-only descriptor forces an OS read error after argument checks.
    let mut writer = fs::OpenOptions::new().write(true).open(&path).unwrap();
    writer.seek(SeekFrom::Start(3)).unwrap();
    assert!(pread(&mut writer, 0, 2, &mut err).is_none());
    assert_eq!(err, READ_FAILED);
    assert_eq!(pread_into(&mut writer, 1, &mut buf, 3, &mut err), 0);
    assert_eq!(err, READ_FAILED);
    assert_eq!(writer.stream_position().unwrap(), 3);
    drop(writer);
    fs::remove_file(&path).unwrap();
    assert!(open_read(alias, &mut err).is_none());
    assert_eq!(err, IS_LINK);
}

#[test]
fn stage_and_publish() {
    let mut err = -1;
    let suffix = temp_suffix(&mut err);
    assert_eq!(err, 0);
    assert_eq!(suffix.len(), 12);
    assert!(suffix
        .bytes()
        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
    let root = std::env::temp_dir().join(format!("pruv_copy_{suffix}"));
    fs::create_dir(&root).unwrap();
    struct Cleanup<'a>(&'a Path);
    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            fs::remove_dir_all(self.0).unwrap();
        }
    }
    let _cleanup = Cleanup(&root);
    let path = |leaf: &str| root.join(leaf).into_os_string().into_string().unwrap();
    let source = path("source");
    let parent = path("new/parent");
    let temp = path("new/parent/tmp");
    let file = path("new/parent/tmp/data");
    let target = path("new/parent/final");
    let bytes: Vec<u8> = (0..200_003).map(|i| i as u8).collect();
    let mut writer = create_new(&source, &mut err).unwrap();
    write_all(&mut writer, &bytes, &mut err);
    assert_eq!(err, 0);
    close_write(writer, &mut err);
    assert_eq!(err, 0);
    assert!(create_new(&source, &mut err).is_none());
    assert_eq!(err, EXISTS);
    let dangling = path("dangling");
    #[cfg(unix)]
    std::os::unix::fs::symlink(path("absent"), &dangling).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(path("absent"), &dangling).unwrap();
    assert!(create_new(&dangling, &mut err).is_none());
    assert_eq!(err, EXISTS);
    assert!(!root.join("absent").exists());
    for _ in 0..2 {
        mkdir(&parent, true, &mut err);
        assert_eq!(err, 0);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for p in [&source, &parent, &path("new")] {
            assert_eq!(fs::metadata(p).unwrap().permissions().mode() & 0o077, 0);
        }
    }
    for cancel in [true, false] {
        mkdir(&temp, false, &mut err);
        assert_eq!(err, 0);
        mkdir(&temp, false, &mut err);
        assert_eq!(err, EXISTS);
        let expected = lstat(&source, &mut err).unwrap();
        let mut input = open_read(&source, &mut err).unwrap();
        assert!(same_file(&expected, &stat(&input, &mut err).unwrap()));
        let mut dest = create_new(&file, &mut err).unwrap();
        if cancel {
            copy_with_cancel(
                &mut input,
                &mut dest,
                || fs::metadata(&file).unwrap().len() > 0,
                &mut err,
            );
            assert_eq!(err, CANCELLED);
        } else {
            fs::rename(&source, path("original")).unwrap();
            fs::write(&source, "replacement").unwrap();
            copy_stream(&mut input, &mut dest, &new_cancel(-1), &mut err);
            assert_eq!(err, 0);
        }
        close_write(dest, &mut err);
        assert_eq!(err, 0);
        close(input);
        if cancel {
            let partial = fs::read(&file).unwrap();
            assert!((1..=65536).contains(&partial.len()));
            assert!(bytes.starts_with(&partial));
            assert_eq!(fs::read_dir(&parent).unwrap().count(), 1);
            remove_tree(&temp, true, &mut err);
            assert_eq!(err, 0);
            assert_eq!(fs::read_dir(&parent).unwrap().count(), 0);
        }
    }
    mkdir(&target, false, &mut err);
    assert_eq!(err, 0);
    let sentinel = path("new/parent/final/keep");
    for empty in [true, false] {
        if !empty {
            fs::write(&sentinel, "keep").unwrap();
        }
        rename_exclusive(&temp, &target, &mut err);
        assert_eq!(err, EXISTS);
        assert_eq!(fs::read(&file).unwrap(), bytes);
    }
    assert_eq!(fs::read(&sentinel).unwrap(), b"keep");
    fs::remove_dir_all(&target).unwrap();
    rename_exclusive(&temp, &target, &mut err);
    assert_eq!(err, 0);
    assert_eq!(fs::read(path("new/parent/final/data")).unwrap(), bytes);
    let outside = path("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(path("outside/keep"), "keep").unwrap();
    let link = path("new/parent/final/link");
    for top in [true, false] {
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_dir(&outside, &link).unwrap();
        let entry = if top {
            format!("{link}///")
        } else {
            target.clone()
        };
        remove_tree(&entry, true, &mut err);
        assert_eq!(err, 0);
        assert_eq!(fs::read(path("outside/keep")).unwrap(), b"keep");
    }
    remove_tree(&target, false, &mut err);
    assert_eq!(err, NOT_FOUND);
    remove_tree(&target, true, &mut err);
    assert_eq!(err, 0);
}

#[cfg(unix)]
#[test]
fn readdir_lossy_names() {
    use std::os::unix::ffi::OsStrExt;
    let dir = std::env::temp_dir().join(format!("pruv_names_{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup<'a>(&'a Path);
    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            fs::remove_dir_all(self.0).unwrap();
        }
    }
    let _cleanup = Cleanup(&dir);
    fs::write(dir.join("summary.json"), "{}").unwrap();
    let bad = dir.join(std::ffi::OsStr::from_bytes(b"bad\xff.json"));
    match fs::write(bad, "") {
        // APFS refuses names that are not UTF-8 (EILSEQ).
        Err(_) if cfg!(target_os = "macos") => return,
        result => result.unwrap(),
    }
    let mut err = -1;
    let mut names: Vec<String> = readdir(dir.to_str().unwrap(), &mut err)
        .into_iter()
        .map(|e| e.name)
        .collect();
    assert_eq!(err, 0);
    names.sort();
    assert_eq!(names, ["bad\u{FFFD}.json", "summary.json"]);
    // A path result cannot be lossy: it is refused.
    let link = dir.join("link");
    std::os::unix::fs::symlink(dir.join(std::ffi::OsStr::from_bytes(b"bad\xff.json")), &link)
        .unwrap();
    let link = link.to_str().unwrap();
    let refused = |text: String, err: i64| {
        assert_eq!(text, "");
        assert_eq!((err, last_os_error()), (READ_FAILED, 0));
    };
    let text = realpath(link, &mut err);
    refused(text, err);
    let text = readlink(link, &mut err);
    refused(text, err);
    let file = fs::File::open(link).unwrap();
    let text = opened_path(&file, &mut err);
    refused(text, err);
}

#[test]
fn access_modes() {
    let path = std::env::temp_dir().join(format!("pruv_access_{}", std::process::id()));
    let name = path.to_str().unwrap();
    let mut err = -1;
    assert!(!access(name, 0, &mut err));
    assert_eq!(err, NOT_FOUND);
    fs::write(&path, b"MZ").unwrap();
    for mode in [-1, 8] {
        assert!(!access(name, mode, &mut err));
        assert_eq!(err, READ_FAILED);
    }
    assert!(access(name, 0, &mut err));
    assert_eq!(err, 0);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(access(name, 6, &mut err));
        assert!(!access(name, 1, &mut err));
        assert_eq!(err, READ_FAILED);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    #[cfg(windows)]
    {
        let original = fs::metadata(&path).unwrap().permissions();
        let mut perms = original.clone();
        perms.set_readonly(true);
        fs::set_permissions(&path, perms).unwrap();
        assert!(access(name, 5, &mut err));
        let writable = access(name, 2, &mut err);
        fs::set_permissions(&path, original).unwrap();
        assert!(!writable);
        assert_eq!(err, READ_FAILED);
    }
    assert!(access(name, 7, &mut err));
    assert_eq!(err, 0);
    fs::remove_file(path).unwrap();
}
