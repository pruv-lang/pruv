"""Generate the Node addon and the LLVM reference runner from the package."""
import os
from pathlib import Path
import shutil
import subprocess
import sys

bridge = Path(__file__).resolve().parents[1]
root = bridge.parents[1]
pkg = root / 'bench/l3/pkgs/regex'
work = bridge / 'target/parity'
work.mkdir(parents=True, exist_ok=True)
compiler = Path(sys.argv[1]).resolve()
clang = os.environ.get('CLANG', 'clang')


def run(*args):
    subprocess.run(args, cwd=work, check=True)


externs = ['--rust-extern', f'pruv_regex={bridge}', '--rust-extern', f'pruv_fs={bridge.parent / "fs"}']
entries = [arg for name in ('exec', 'match_all')
           for arg in ('--napi-entry', 'crate::engine::' + name)]
run(compiler, pkg / 'cancel.pruv', *externs, '--emit', 'napi', *entries, '-o', 'addon.rs')
# LLVM refuses trusted Cancel handles. Keep the deterministic handle test
# in a separate Rust module so that the shared driver still runs on LLVM.
run(compiler, pkg / 'cancel.pruv', *externs, '--emit', 'rs', '-o', 'cancel.rs')
run(compiler, pkg / 'regex.pruv', *externs, '--emit', 'rs', '-o', 'sync.rs',
    '--also-llvm', 'driver.ll', 'bindings.rs')
run(clang, '-O2', '-c', 'driver.ll', '-o', 'driver.o')
run(clang, '-O2', '-std=c11', '-DPRUV_RUST_ALLOCATOR', '-c', root / 'pruvc/runtime.c', '-o', 'runtime.o')
(work / 'Cargo.toml').write_text('''[package]
name = "regex_parity"
version = "0.1.0"
edition = "2021"

[workspace]

[lib]
crate-type = ["cdylib"]
path = "addon.rs"

[[bin]]
name = "compare"
path = "compare.rs"

[dependencies]
pruv_regex = { path = "../.." }
pruv_fs = { path = "../../../fs" }
napi = { version = "=3.17.0", default-features = false, features = ["napi8"] }
napi-derive = "=3.8.0"

[build-dependencies]
napi-build = "=2.7.0"
''', encoding='utf8')
(work / 'build.rs').write_text('''fn main() {
    napi_build::setup();
    for file in ["driver.o", "runtime.o"] {
        println!("cargo:rustc-link-arg-bin=compare={}", std::env::current_dir().unwrap().join(file).display());
    }
}''', encoding='utf8')
shutil.copyfile(bridge / 'parity/compare.rs', work / 'compare.rs')
shutil.copyfile(bridge / 'parity/Cargo.lock', work / 'Cargo.lock')
run(os.environ.get('CARGO', 'cargo'), 'build', '--release', '--locked', '--target-dir', work / 'target')
out = work / 'target/release'
lib = {'win32': 'regex_parity.dll', 'darwin': 'libregex_parity.dylib'}.get(sys.platform, 'libregex_parity.so')
shutil.copyfile(out / lib, work / 'regex.node')
