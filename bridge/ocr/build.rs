fn main() {
    println!("cargo:rerun-if-changed=vendor");
    println!("cargo:rerun-if-changed=image.cpp");
    println!("cargo:rerun-if-changed=monitor.h");
    println!("cargo:rerun-if-changed=qsort.c");
    println!("cargo:rerun-if-changed=pruv_qsort.h");
    println!("cargo:rerun-if-changed=checkpoints.cmake");
    println!("cargo:rerun-if-changed=CMakeLists.txt");
    let mut cfg = cmake::Config::new(".");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cfg.define("CMAKE_OSX_DEPLOYMENT_TARGET", "13.0");
    }
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // cmake-rs supplies flags without optimization for the VS generator.
        cfg.define("CMAKE_C_FLAGS_RELEASE", "/MD /O2 /DNDEBUG")
            .define("CMAKE_CXX_FLAGS_RELEASE", "/MD /O2 /DNDEBUG /EHsc");
        if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64") {
            cfg.define("PRUV_MSVC_ARM64", "ON");
        }
    }
    let out = cfg.profile("Release").build_target("ocr").build();
    println!("cargo:rustc-link-search=native={}/build/lib", out.display());
    for lib in ["tesseract", "lept"] {
        println!("cargo:rustc-link-lib=static={lib}");
    }
    match std::env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
        "macos" => println!("cargo:rustc-link-lib=c++"),
        "linux" => println!("cargo:rustc-link-lib=stdc++"),
        _ => {}
    }
}
