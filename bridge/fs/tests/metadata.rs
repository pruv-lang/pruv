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
    assert_eq!(f.stream_position().unwrap(), 1);
    close(f);
    // A write-only descriptor forces an OS read error after argument checks.
    let mut writer = fs::OpenOptions::new().write(true).open(&path).unwrap();
    writer.seek(SeekFrom::Start(3)).unwrap();
    assert!(pread(&mut writer, 0, 2, &mut err).is_none());
    assert_eq!(err, READ_FAILED);
    assert_eq!(writer.stream_position().unwrap(), 3);
    drop(writer);
    fs::remove_file(&path).unwrap();
    assert!(open_read(alias, &mut err).is_none());
    assert_eq!(err, IS_LINK);
}
