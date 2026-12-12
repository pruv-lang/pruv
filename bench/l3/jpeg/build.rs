use std::{env, path::PathBuf, process::Command};

fn main() {
    let compiler = env::var_os("PRUVC").unwrap_or_else(|| "pruvc".into());
    println!("cargo:rerun-if-env-changed=PRUVC");
    if std::path::Path::new(&compiler).is_file() {
        println!("cargo:rerun-if-changed={}", compiler.to_string_lossy());
    }
    for file in ["job.pruv", "../../l0/image_shrink.pruv", "src/lib.rs"] {
        println!("cargo:rerun-if-changed={file}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("job.rs");
    let status = Command::new(compiler)
        .args([
            "job.pruv",
            "--lib",
            "../../l0",
            "--backend",
            "rust",
            "--emit",
            "rs",
            "--rust-extern",
            "jpeg_host=src/lib.rs",
            "-o",
        ])
        .arg(out)
        .status()
        .expect("set PRUVC to the absolute path of the Rust pruvc binary");
    assert!(status.success(), "JPEG verification failed");
}
