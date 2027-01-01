//! Mounts the bridge as a module, the way a consumer's native crate does with `include!`. Only
//! `path_host::path` exists at the crate root; `cargo test` builds this, so a generated file that
//! names anything else there fails the build.
#[allow(dead_code, unused_imports)]
#[path = "../src/lib.rs"]
mod filesystem;

extern crate self as path_host;

mod path {
    pub(crate) use crate::filesystem::*;
}

fn main() {
    let mut err = 0;
    let spelled = filesystem::realpath_spelled(".", &mut err);
    assert_eq!(err, 0);
    assert!(!spelled.is_empty());
}
