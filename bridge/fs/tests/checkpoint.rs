use pruv_fs::*;
use std::fs;

#[test]
fn checkpoint_operations() {
    let root = std::env::temp_dir().join(format!("pruv-checkpoint-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    struct Cleanup<'a>(&'a std::path::Path);
    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.0);
        }
    }
    let _cleanup = Cleanup(&root);
    let path = |name: &str| root.join(name).to_str().unwrap().to_owned();
    let (src, dst, dir, link) = (path("src"), path("dst"), path("dir"), path("link"));
    let mut e = -1;
    let mask = umask(&mut e);
    assert_eq!(e, 0);
    assert!((0..=0o777).contains(&mask));
    #[cfg(windows)]
    assert_eq!(mask, 0);
    let mut f = create_new(&src, &mut e).unwrap();
    assert!(create_new(&src, &mut e).is_none());
    assert_eq!(e, EXISTS);
    write_all(&mut f, b"original", &mut e);
    assert_eq!(e, 0);
    e = -1;
    close_write(f, &mut e);
    assert_eq!(e, 0);
    let a = open_read(&src, &mut e).unwrap();
    let b = open_read(&src, &mut e).unwrap();
    let s = stat(&a, &mut e).unwrap();
    assert_eq!(s.nlink, 1);
    assert_eq!(s.mtime_ns, lstat(&src, &mut e).unwrap().mtime_ns);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = fs::metadata(&src).unwrap();
        assert_eq!(s.mode, m.mode() as i64);
        assert_eq!(s.mode & 0o777, 0o600 & !mask);
        assert_eq!(s.mtime_ns, m.mtime() * 1_000_000_000 + m.mtime_nsec());
        assert_eq!(s.ctime_ns, m.ctime() * 1_000_000_000 + m.ctime_nsec());
        assert_eq!(s.atime_ns, m.atime() * 1_000_000_000 + m.atime_nsec());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        let m = a.metadata().unwrap();
        assert_eq!(s.mode, 0o666);
        assert_eq!(
            s.atime_ns,
            (m.last_access_time() as i64 - 116_444_736_000_000_000) * 100
        );
        assert_eq!(
            s.mtime_ns,
            (m.last_write_time() as i64 - 116_444_736_000_000_000) * 100
        );
        assert!(s.ctime_ns > 0 && s.ctime_ns % 100 == 0);
    }
    fs::hard_link(&src, path("hard")).unwrap();
    assert_eq!(stat(&a, &mut e).unwrap().nlink, 2);
    assert!(lock_file(&a, &mut e));
    assert!(!lock_file(&b, &mut e));
    assert_eq!(e, 0);
    close(a);
    assert!(lock_file(&b, &mut e));
    close(b);
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            SetFileAttributesW, FILE_ATTRIBUTE_READONLY,
        };
        let name: Vec<_> = std::ffi::OsStr::new(&src)
            .encode_wide()
            .chain([0])
            .collect();
        // SAFETY: the terminated name remains live throughout the call.
        assert_ne!(
            unsafe { SetFileAttributesW(name.as_ptr(), FILE_ATTRIBUTE_READONLY) },
            0
        );
        for relative in ["C:.", "C:.."] {
            assert!(!rmdir_if_empty(relative, &mut e));
            assert_eq!(e, READ_FAILED);
        }
    }
    chmod(&src, 0o444, &mut e);
    assert_eq!(e, 0);
    assert!(fs::metadata(&src).unwrap().permissions().readonly());
    assert_eq!(lstat(&src, &mut e).unwrap().mode & 0o777, 0o444);
    chmod(&src, 0o600, &mut e);
    assert_eq!(e, 0);
    assert!(!fs::metadata(&src).unwrap().permissions().readonly());
    chmod(&src, -1, &mut e);
    assert_eq!(e, READ_FAILED);
    chmod(&src, 0o10000, &mut e);
    assert_eq!(e, READ_FAILED);
    assert!(readlink(&src, &mut e).is_empty());
    assert_eq!(e, READ_FAILED);
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        std::os::unix::fs::symlink(std::ffi::OsStr::from_bytes(&[0xff]), &link).unwrap();
        assert!(readlink(&link, &mut e).is_empty());
        assert_eq!(e, READ_FAILED);
        fs::remove_file(&link).unwrap();
    }
    assert!(statfs_free(&src, &mut e) >= 0);
    assert_eq!(e, 0);
    statfs_free(&dst, &mut e);
    assert_eq!(e, NOT_FOUND);
    clone_file(&src, &dst, &mut e);
    assert_eq!(e, 0);
    fs::write(&src, b"changed").unwrap();
    clone_file(&src, &dst, &mut e);
    assert_eq!(e, EXISTS);
    assert_eq!(fs::read(&dst).unwrap(), b"original");
    let unaligned: Vec<u8> = (0..65536 + 4096 + 100).map(|i| (i % 251) as u8).collect();
    fs::write(path("blocks"), &unaligned).unwrap();
    clone_file(&path("blocks"), &path("copy"), &mut e);
    assert_eq!(e, 0);
    assert_eq!(fs::read(path("copy")).unwrap(), unaligned);
    fs::create_dir(&dir).unwrap();
    for part in [".", ".."] {
        assert!(!rmdir_if_empty(&format!("{dir}/{part}/"), &mut e));
        assert_eq!(e, READ_FAILED);
    }
    clone_file(&dir, &path("refused"), &mut e);
    assert_eq!(e, READ_FAILED);
    // A refused source has no OS code, whatever failed before.
    for copy in [clone_file, copy_exclusive] {
        assert!(lstat(&path("missing"), &mut e).is_none());
        assert_ne!(last_os_error(), 0);
        copy(&dir, &path("refused"), &mut e);
        assert_eq!((e, last_os_error()), (READ_FAILED, 0));
    }
    unlink(&dir, &mut e);
    assert_ne!(e, 0);
    assert!(!rmdir_if_empty(root.to_str().unwrap(), &mut e));
    assert_eq!(e, 0);
    assert!(rmdir_if_empty(&dir, &mut e));
    assert!(!rmdir_if_empty(&dir, &mut e));
    assert_eq!(e, NOT_FOUND);
    fs::create_dir(&dir).unwrap();
    #[cfg(windows)]
    let can_link = match std::os::windows::fs::symlink_file("src", &link) {
        Ok(()) => {
            fs::remove_file(&link).unwrap();
            true
        }
        Err(e) if e.raw_os_error() == Some(1314) => false,
        Err(e) => panic!("{e}"),
    };
    #[cfg(unix)]
    let can_link = true;
    for directory in [false, true].into_iter().filter(|_| can_link) {
        symlink(
            if directory { "dir" } else { "src" },
            &link,
            directory,
            &mut e,
        );
        assert_eq!(e, 0);
        assert_eq!(
            readlink(&format!("{link}/"), &mut e),
            if directory { "dir" } else { "src" }
        );
        assert_eq!(e, 0);
        assert!(create_new(&link, &mut e).is_none());
        assert_eq!(e, EXISTS);
        if !directory {
            chmod(&link, 0o444, &mut e);
            assert_eq!(e, 0);
            assert!(fs::metadata(&src).unwrap().permissions().readonly());
            chmod(&src, 0o600, &mut e);
            assert_eq!(e, 0);
        }
        assert!(!rmdir_if_empty(&format!("{link}/"), &mut e));
        assert_ne!(e, 0);
        clone_file(&link, &path("refused"), &mut e);
        assert_eq!(e, IS_LINK);
        assert!(!root.join("refused").exists());
        assert!(root.join("dir").is_dir());
        unlink(&format!("{link}/"), &mut e);
        assert_eq!(e, 0);
    }
    assert_eq!(fs::read(&src).unwrap(), b"changed");
    chmod(&dst, 0o444, &mut e);
    assert_eq!(e, 0);
    unlink(&dst, &mut e);
    assert_eq!(e, 0);
    unlink(&dst, &mut e);
    assert_eq!(e, NOT_FOUND);
    fs::remove_dir_all(&root).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn clone_across_volumes_falls_back_to_copy() {
    use std::os::unix::fs::MetadataExt;
    let tmp = std::env::temp_dir();
    let shm = std::path::Path::new("/dev/shm");
    let Ok(meta) = shm.metadata() else { return };
    if tmp.metadata().unwrap().dev() == meta.dev() || !access("/dev/shm", 3, &mut 0) {
        return;
    }
    let name = format!("pruv-clone-{}", std::process::id());
    let src = tmp.join(&name);
    let dst = shm.join(name);
    let mut err = -1;
    let mut input = create_new(src.to_str().unwrap(), &mut err).unwrap();
    write_all(&mut input, b"cross-device", &mut err);
    assert_eq!(err, 0);
    close_write(input, &mut err);
    assert_eq!(err, 0);
    clone_file(src.to_str().unwrap(), dst.to_str().unwrap(), &mut err);
    fs::remove_file(src).unwrap();
    assert_eq!(err, 0);
    let bytes = fs::read(&dst).unwrap();
    fs::remove_file(dst).unwrap();
    assert_eq!(bytes, b"cross-device");
}
