//! build-time code identity for the module proof records (`--module-cache`), used where the running
//! executable cannot be read race-free (every target except Linux, which hashes /proc/self/exe instead).
//! PRUV_BUILD_ID = sha256 of: every file under pruvc-rs/crates, pruvc-rs/{Cargo.toml,Cargo.lock,rust-toolchain.toml},
//! stdlib/, pruvc/runtime.c, the `rustc -vV` output and the target/profile/flag variables. Any change in these reruns
//! this script (rerun-if-changed on each path, directories are scanned recursively by cargo) and rebuilds the crate.

use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn walk(root: &Path, rel: &Path, h: &mut Sha256) {
    let p = root.join(rel);
    let md = fs::symlink_metadata(&p).unwrap_or_else(|e| panic!("stat {}: {e}", p.display()));
    if md.is_dir() {
        let mut names: Vec<_> = fs::read_dir(&p)
            .expect("read_dir")
            .map(|e| e.expect("dir entry").file_name())
            .collect();
        names.sort();
        for n in names {
            walk(root, &rel.join(n), h);
        }
    } else {
        let bytes = if md.file_type().is_symlink() {
            fs::read_link(&p)
                .expect("read_link")
                .to_string_lossy()
                .into_owned()
                .into_bytes()
        } else {
            fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
        };
        h.update(rel.to_string_lossy().as_bytes());
        h.update([0u8]);
        h.update((bytes.len() as u64).to_le_bytes());
        h.update(&bytes);
    }
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let ws = manifest.join("../..");
    let repo = ws.join("..");
    let mut h = Sha256::new();
    let inputs: [(&Path, &str); 6] = [
        (&ws, "crates"),
        (&ws, "Cargo.toml"),
        (&ws, "Cargo.lock"),
        (&ws, "rust-toolchain.toml"),
        (&repo, "stdlib"),
        (&repo, "pruvc/runtime.c"),
    ];
    for (base, rel) in inputs {
        println!("cargo:rerun-if-changed={}", base.join(rel).display());
        h.update(b"path\0");
        walk(base, Path::new(rel), &mut h);
    }
    let rustc = env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let out = std::process::Command::new(&rustc)
        .arg("-vV")
        .output()
        .expect("rustc -vV");
    assert!(out.status.success(), "rustc -vV failed");
    h.update(b"rustc\0");
    h.update(&out.stdout);
    for v in [
        "TARGET",
        "HOST",
        "PROFILE",
        "OPT_LEVEL",
        "DEBUG",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_CFG_TARGET_FEATURE",
    ] {
        println!("cargo:rerun-if-env-changed={v}");
        h.update(v.as_bytes());
        h.update([0u8]);
        h.update(env::var(v).unwrap_or_default().as_bytes());
        h.update([0u8]);
    }
    lock_z3_version(&mut h);
    let id: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    println!("cargo:rustc-env=PRUV_BUILD_ID={id}");
}

/// M3_C4_SPEC §2 version lock: the linked Z3 must be 5.3.3.0, either the vendored z3-src 503.3.0 build
/// (public builds and CI) or the same source prebuilt once and selected by a `[target.<triple>.z3]` build-script
/// override in ~/.cargo/config.toml: tools/build_local_z3.sh on a developer machine, tools/ci/z3_windows.sh in Windows CI.
/// z3-sys (`links = "z3"`) passes its version as DEP_Z3_VERSION_*; the override also passes `prebuilt`,
/// whose header, stamp and archive hash are checked here so a different or replaced library fails the build.
fn lock_z3_version(h: &mut Sha256) {
    for v in [
        "DEP_Z3_VERSION_MAJOR",
        "DEP_Z3_VERSION_MINOR",
        "DEP_Z3_VERSION_PATCH",
        "DEP_Z3_PREBUILT",
    ] {
        println!("cargo:rerun-if-env-changed={v}");
    }
    let got: Vec<String> = [
        "DEP_Z3_VERSION_MAJOR",
        "DEP_Z3_VERSION_MINOR",
        "DEP_Z3_VERSION_PATCH",
    ]
    .iter()
    .map(|v| env::var(v).unwrap_or_default())
    .collect();
    assert!(
        got == ["5", "3", "3"],
        "pruv-proof requires Z3 5.3.3.0 (M3_C4_SPEC §2), z3-sys reports '{}'",
        got.join(".")
    );
    let Ok(dir) = env::var("DEP_Z3_PREBUILT") else {
        return;
    };
    let dir = PathBuf::from(dir);
    let header = dir.join("include/z3_version.h");
    let stamp_path = dir.join("PRUV_Z3_STAMP");
    let lib = ["lib/libz3.a", "lib64/libz3.a", "lib/libz3-static.lib"]
        .iter()
        .map(|f| dir.join(f))
        .find(|p| p.exists());
    let lib = lib.unwrap_or_else(|| panic!("prebuilt Z3 at {} has no library", dir.display()));
    for p in [&header, &stamp_path, &lib] {
        println!("cargo:rerun-if-changed={}", p.display());
    }
    let header_text =
        fs::read_to_string(&header).unwrap_or_else(|e| panic!("read {}: {e}", header.display()));
    assert!(
        header_text
            .lines()
            .any(|l| l.starts_with("#define Z3_FULL_VERSION") && l.contains("\"5.3.3.0\"")),
        "prebuilt Z3 header {} is not 5.3.3.0 (M3_C4_SPEC §2)",
        header.display()
    );
    let stamp = fs::read_to_string(&stamp_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", stamp_path.display()));
    let field = |k: &str| {
        stamp
            .lines()
            .find_map(|l| l.strip_prefix(k))
            .unwrap_or_default()
            .to_string()
    };
    assert!(
        field("z3_src=") == "503.3.0" && field("z3=") == "5.3.3.0",
        "prebuilt Z3 stamp {} is not z3-src 503.3.0 / Z3 5.3.3.0; rebuild with tools/build_local_z3.sh",
        stamp_path.display()
    );
    let sha: String = Sha256::digest(fs::read(&lib).expect("read the Z3 library"))
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert!(
        field("libz3_sha256=") == sha,
        "prebuilt {} does not match its stamp; rebuild with tools/build_local_z3.sh",
        lib.display()
    );
    h.update(b"z3-prebuilt\0");
    h.update(stamp.as_bytes());
}
