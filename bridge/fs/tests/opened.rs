//! `opened_path` and `rename`: what each platform does.
use pruv_fs::*;
use std::fs;
use std::path::PathBuf;

/// A fresh folder, in the canonical form `realpath` returns.
fn folder(name: &str) -> (PathBuf, impl Fn(&str) -> String) {
    let dir = std::env::temp_dir().join(format!("pruv_fs_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();
    let mut err = -1;
    let root = realpath(dir.to_str().unwrap(), &mut err);
    assert_eq!(err, 0);
    let base = PathBuf::from(&root);
    (dir, move |name: &str| {
        base.join(name).to_str().unwrap().to_owned()
    })
}

#[test]
fn opened_path_follows_the_file() {
    let (dir, path) = folder("opened");
    let mut err = -1;
    fs::write(path("first"), b"x").unwrap();
    let file = open_read(&path("first"), &mut err).unwrap();
    assert_eq!(opened_path(&file, &mut err), path("first"));
    assert_eq!(err, 0);

    // The answer is the path at the time of the call.
    fs::rename(path("first"), path("second")).unwrap();
    assert_eq!(opened_path(&file, &mut err), path("second"));
    assert_eq!(err, 0);

    fs::remove_file(path("second")).unwrap();
    let after = opened_path(&file, &mut err);
    // A removed file: Linux marks the old name, macOS keeps it and NTFS
    // answers a name under `\$Extend\$Deleted`.
    #[cfg(target_os = "linux")]
    assert_eq!((after, err), (path("second") + " (deleted)", 0));
    #[cfg(target_vendor = "apple")]
    assert_eq!((after, err), (path("second"), 0));
    #[cfg(windows)]
    {
        assert_eq!(err, 0);
        assert!(after.contains("\\$Extend\\$Deleted\\"), "{after:?}");
    }
    close(file);
    fs::remove_dir_all(dir).unwrap();
}

/// A parent folder swapped for a link: the opened path leaves the folder.
#[cfg(unix)]
#[test]
fn opened_path_resolves_a_swapped_parent() {
    let (dir, path) = folder("swapped");
    let mut err = -1;
    fs::create_dir(path("outside")).unwrap();
    fs::write(path("outside/f"), b"x").unwrap();
    std::os::unix::fs::symlink(path("outside"), path("inside")).unwrap();
    let file = open_read(&path("inside/f"), &mut err).unwrap();
    assert_eq!(opened_path(&file, &mut err), path("outside/f"));
    assert_eq!(err, 0);
    close(file);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rename_moves_folders() {
    let (dir, path) = folder("rename");
    let mut err = -1;
    fs::create_dir(path("from")).unwrap();
    fs::write(path("from/inner"), b"one").unwrap();
    rename(&path("from"), &path("to"), &mut err);
    assert_eq!(err, 0);
    assert_eq!(fs::read(path("to/inner")).unwrap(), b"one");

    rename(&path("from"), &path("other"), &mut err);
    assert_eq!(err, NOT_FOUND);

    // A folder with content is never replaced.
    fs::create_dir(path("full")).unwrap();
    fs::write(path("full/kept"), b"two").unwrap();
    rename(&path("to"), &path("full"), &mut err);
    assert!(err != 0);
    assert!(dir.join("to/inner").is_file() && dir.join("full/kept").is_file());

    // A folder never replaces a file.
    fs::write(path("plain"), b"five").unwrap();
    rename(&path("to"), &path("plain"), &mut err);
    assert!(err != 0);
    assert_eq!(fs::read(path("plain")).unwrap(), b"five");
    assert!(dir.join("to/inner").is_file());

    // Unix replaces an empty folder and a file by a file; Windows neither.
    fs::create_dir(path("empty")).unwrap();
    rename(&path("to"), &path("empty"), &mut err);
    #[cfg(unix)]
    assert_eq!((err, dir.join("empty/inner").is_file()), (0, true));
    #[cfg(windows)]
    assert_eq!((err, dir.join("to/inner").is_file()), (EXISTS, true));

    fs::write(path("new"), b"three").unwrap();
    fs::write(path("old"), b"four").unwrap();
    rename(&path("new"), &path("old"), &mut err);
    #[cfg(unix)]
    assert_eq!(
        (err, fs::read(path("old")).unwrap()),
        (0, b"three".to_vec())
    );
    #[cfg(windows)]
    assert_eq!(
        (err, fs::read(path("old")).unwrap()),
        (EXISTS, b"four".to_vec())
    );
    fs::remove_dir_all(dir).unwrap();
}
