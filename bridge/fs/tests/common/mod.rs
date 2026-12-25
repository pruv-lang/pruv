//! Shared by the integration tests of this crate.
use pruv_fs::realpath;
use std::fs;
use std::path::PathBuf;

/// A fresh folder, in the canonical form `realpath` returns.
pub fn folder(name: &str) -> (PathBuf, impl Fn(&str) -> String) {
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
