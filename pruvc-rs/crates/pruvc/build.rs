//! Compiles the original `pruvc/runtime.c` (read in place, never copied) for
//! the cargo TARGET in four variants and leaves one object per variant in
//! OUT_DIR: rt_malloc.o, rt_malloc_count.o, rt_rust.o, rt_rust_count.o.
//! On MSVC the count variants use GCC `__attribute__((constructor))`, so they
//! are not built; an empty file is written instead and runtime.rs treats an
//! empty object as "missing" (target_runtime_missing).
//! On a macOS target the malloc variant is also built for the other macOS
//! architecture (rt_mac_sibling.o) so one pruvc can emit both halves of a
//! universal static library. Elsewhere that file is empty.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const RUNTIME_C: &str = "../../../pruvc/runtime.c";

fn build_variant(out: &PathBuf, name: &str, defines: &[&str], target: Option<&str>) {
    let dest = out.join(format!("rt_{name}.o"));
    // One private out_dir per variant: object file names derive from the
    // source path, so variants would otherwise overwrite each other.
    let work = out.join(format!("rt_work_{name}"));
    fs::create_dir_all(&work).expect("create variant dir");
    let mut b = cc::Build::new();
    b.file(RUNTIME_C)
        .out_dir(&work)
        .opt_level(2)
        .warnings(false)
        .cargo_metadata(false)
        .pic(true);
    if let Some(t) = target {
        b.target(t);
    }
    // Same minimum macOS as the program object (target.rs LLVM triples); cc
    // would otherwise stamp the SDK version and every link of an older
    // deployment target warns "built for newer macOS version".
    let triple = target.map_or_else(|| env::var("TARGET").expect("TARGET"), str::to_string);
    match triple.as_str() {
        "aarch64-apple-darwin" => {
            b.flag("-mmacosx-version-min=11.0");
        }
        "x86_64-apple-darwin" => {
            b.flag("-mmacosx-version-min=10.15");
        }
        _ => {}
    }
    if b.get_compiler().is_like_msvc() {
        b.static_crt(true).flag("/Zl").flag("/std:c11");
    } else {
        b.flag("-std=c11");
    }
    for d in defines {
        b.define(d, None);
    }
    let objs = b.compile_intermediates();
    assert_eq!(objs.len(), 1, "runtime.c must yield exactly one object");
    fs::copy(&objs[0], &dest).expect("copy runtime object");
}

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !text.is_empty()).then_some(text)
}

/// `pruvc --version`: a release prints its version, a `-dev` build also names the commit.
fn version() {
    let version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let commit = version
        .ends_with("-dev")
        .then(|| git(&["rev-parse", "--short=12", "HEAD"]))
        .flatten();
    match commit {
        Some(commit) => println!("cargo:rustc-env=PRUVC_VERSION={version}+{commit}"),
        None => println!("cargo:rustc-env=PRUVC_VERSION={version}"),
    }
    // The reflog grows with every commit and checkout. A missing path would rerun this script on every build.
    if let Some(log) = git(&["rev-parse", "--git-path", "logs/HEAD"]) {
        if std::path::Path::new(&log).exists() {
            println!("cargo:rerun-if-changed={log}");
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    version();
    if !cfg!(feature = "llvm") {
        return;
    }
    println!("cargo:rerun-if-changed={RUNTIME_C}");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let target = env::var("TARGET").expect("TARGET");
    println!("cargo:rustc-env=PRUVC_RT_TARGET={target}");
    let msvc = target.ends_with("-msvc");

    build_variant(&out, "malloc", &[], None);
    build_variant(&out, "rust", &["PRUV_RUST_ALLOCATOR"], None);
    let sibling = match target.as_str() {
        "aarch64-apple-darwin" => "x86_64-apple-darwin",
        "x86_64-apple-darwin" => "aarch64-apple-darwin",
        _ => "",
    };
    println!("cargo:rustc-env=PRUVC_RT_SIBLING={sibling}");
    if sibling.is_empty() {
        fs::write(out.join("rt_mac_sibling.o"), b"").unwrap();
    } else {
        build_variant(&out, "mac_sibling", &[], Some(sibling));
    }
    if msvc {
        fs::write(out.join("rt_malloc_count.o"), b"").unwrap();
        fs::write(out.join("rt_rust_count.o"), b"").unwrap();
    } else {
        build_variant(&out, "malloc_count", &["PRUV_COUNT_ALLOCS"], None);
        build_variant(
            &out,
            "rust_count",
            &["PRUV_RUST_ALLOCATOR", "PRUV_COUNT_ALLOCS"],
            None,
        );
    }
}
