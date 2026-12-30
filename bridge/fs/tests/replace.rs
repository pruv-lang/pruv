use pruv_fs::*;
use std::fs;

// The /dev folder refuses F_FULLFSYNC with ENOTSUP, as a folder on an SMB volume does.
#[cfg(target_os = "macos")]
#[test]
fn sync_where_the_full_flush_is_refused() {
    let mut err = -1;
    sync_dir("/dev", &mut err);
    assert_eq!(err, 0);
}

#[test]
fn replace_and_sync() {
    let dir = std::env::temp_dir().join(format!("pruv_fs_replace_{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = |name: &str| dir.join(name).to_str().unwrap().to_owned();
    let mut err = -1;

    fs::write(path("new"), b"one").unwrap();
    rename_replace(&path("new"), &path("target"), &mut err);
    assert_eq!(err, 0);
    assert_eq!(fs::read(path("target")).unwrap(), b"one");

    let mut file = create_new(&path("tmp"), &mut err).unwrap();
    write_all(&mut file, b"two", &mut err);
    sync_file(&mut file, &mut err);
    assert_eq!(err, 0);
    close_write(file, &mut err);
    assert_eq!(err, 0);
    rename_replace(&path("tmp"), &path("target"), &mut err);
    assert_eq!(err, 0);
    assert_eq!(fs::read(path("target")).unwrap(), b"two");
    assert!(!dir.join("tmp").exists());
    sync_dir(dir.to_str().unwrap(), &mut err);
    assert_eq!(err, 0);

    fs::create_dir(path("sub")).unwrap();
    fs::write(path("other"), b"three").unwrap();
    rename_replace(&path("other"), &path("sub"), &mut err);
    assert_eq!(err, READ_FAILED);
    assert!(dir.join("sub").is_dir());
    fs::create_dir(path("srcdir")).unwrap();
    rename_replace(&path("srcdir"), &path("target"), &mut err);
    assert_eq!(err, READ_FAILED);
    assert!(dir.join("srcdir").is_dir());
    assert_eq!(fs::read(path("target")).unwrap(), b"two");
    fs::create_dir(path("emptydir")).unwrap();
    rename_replace(&path("srcdir"), &path("emptydir"), &mut err);
    assert_eq!(err, READ_FAILED);
    assert!(dir.join("srcdir").is_dir() && dir.join("emptydir").is_dir());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(path("target"), path("link")).unwrap();
        fs::write(path("fresh"), b"four").unwrap();
        rename_replace(&path("fresh"), &path("link"), &mut err);
        assert_eq!(err, 0);
        assert!(!fs::symlink_metadata(path("link")).unwrap().is_symlink());
        assert_eq!(fs::read(path("link")).unwrap(), b"four");
        assert_eq!(fs::read(path("target")).unwrap(), b"two");
    }
    rename_replace(&path("missing"), &path("target"), &mut err);
    assert_eq!(err, NOT_FOUND);

    fs::write(path("lazy"), b"five").unwrap();
    rename_replace_nosync(&path("lazy"), &path("target"), &mut err);
    assert_eq!(err, 0);
    assert_eq!(fs::read(path("target")).unwrap(), b"five");
    assert!(!dir.join("lazy").exists());
    rename_replace_nosync(&path("srcdir"), &path("emptydir"), &mut err);
    assert_eq!(err, READ_FAILED);
    assert!(dir.join("srcdir").is_dir() && dir.join("emptydir").is_dir());
    rename_replace_nosync(&path("missing"), &path("target"), &mut err);
    assert_eq!(err, NOT_FOUND);
    sync_dir(&path("missing"), &mut err);
    assert_eq!(err, NOT_FOUND);

    fs::remove_dir_all(&dir).unwrap();
}
