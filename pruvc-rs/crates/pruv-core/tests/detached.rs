// Use a separate, single-threaded process so cargo's test runner and other
// tests cannot contribute to the global allocation counter.
use pruv_core::codegen::{async_prelude, async_proc_prelude, net_prelude, proc_prelude};
use std::{fs, process::Command};

#[test]
fn detached_spawn_reap() {
    let dir = std::env::temp_dir().join(format!("pruv-detached-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(dir.clone());
    for event in [false, true] {
        let prelude = if event {
            net_prelude("") + &async_prelude("") + &async_proc_prelude("", "")
        } else {
            proc_prelude("")
        };
        let file = dir.join("driver.rs");
        let exe = dir.join(if cfg!(windows) {
            "driver.exe"
        } else {
            "driver"
        });
        fs::write(
            &file,
            format!(
                r#"
            #![allow(dead_code, unused, non_camel_case_types, non_snake_case)]
            fn pruv_ud(what: &str) -> ! {{ panic!("{{what}}") }}
            fn pruv_g6_repr(what: &str) -> ! {{ panic!("{{what}}") }}
            {prelude}
            {}
            fn main() {{ check_detached(); }}
        "#,
                include_str!("../../../../tests/g10_proc/detached.rs")
            ),
        )
        .unwrap();
        let mut rustc = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
        if event {
            rustc.args(["--cfg", "event_loop"]);
        }
        assert!(rustc
            .args(["--edition=2021", "-O"])
            .arg(file)
            .arg("-o")
            .arg(&exe)
            .status()
            .unwrap()
            .success());
        assert!(Command::new(exe).status().unwrap().success());
    }
}
