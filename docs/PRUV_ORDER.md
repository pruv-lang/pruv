# Ordering a macOS or Linux cdylib with `pruv-order`

The first link reveals the surviving functions and their build-specific Rust
names after optimization. `pruv-order` reads unstripped thin Mach-O or
little-endian ELF64 (arm64 or x86-64) and writes raw linker names, including
the platform's original underscores. ELF needs `.symtab` with defined
`STT_FUNC` entries in `.text`. Strip only after verification. The tool never
links. In the cdylib crate, with the tool on PATH, run the final link again
with the same inputs and only the order file added. Cargo may rebuild the
final crate. Keep the toolchain, features, profile and dependencies unchanged.

```sh
cargo build --release --locked
# macOS (Apple ld)
lib=target/release/libprocesses_pruv.dylib
pruv-order --strict "$lib" entries.txt -o hot.order
cargo rustc --release --locked --lib -- -C "link-arg=-Wl,-order_file,$PWD/hot.order"
pruv-order --verify "$lib" hot.order
```

On Linux, use ELF lld with function sections for both links. For example,
set `RUSTFLAGS="-C link-arg=-fuse-ld=lld"` before the first Cargo build.
Use the following commands after that build. GNU ld.bfd does not generally
accept lld's `--symbol-ordering-file`. Check the linker in use and select
lld if the flag is unavailable.

```sh
lib=target/release/libprocesses_pruv.so
pruv-order --strict "$lib" entries.txt -o hot.order
cargo rustc --release --locked --lib -- -C "link-arg=-Wl,--symbol-ordering-file=$PWD/hot.order"
pruv-order --verify "$lib" hot.order
```

Use one entry per line. Outside braces, `#` starts a comment at the beginning
of a line or after whitespace. Paths such as `QUEUE::{K#0}::{closure#0}` keep
their ordinals. Examples include
`@export runCommand` (or `@export export_run_command`), `std::process::Child::kill`
and legacy or v0 Rust symbols from a previous link. An exact linker name wins
over a hashless match. An export selects the callback and surviving Job/OutputJob
compute and resolve methods. Unmatched entries go to stderr and `--strict`
exits 2 before writing. If no entry matches, the tool always exits 2 and
leaves the output untouched. Omit `-o` for stdout.

The input format sets the default for direct callees:

- **Mach-O** keeps only the requested roots. On macOS, expanding the list
  increased first-call resident memory and minor page faults in a measured
  Node module without a meaningful latency improvement.
- **ELF** includes direct callees. On Linux, grouping callees eliminated extra
  executable pages on a terminal cancellation path in the same module.
  Read-only data can still increase resident memory.

Use `--callees` to force expansion or `--no-callees` to disable it. With
`--verify`, the same defaults and flags control disassembly and callee
reporting. Verification always checks the supplied order file as written.

On ELF with callee expansion enabled, a non-strict profile for an addon
defining `napi_register_module_v1` groups registration functions first.
For process captures it then groups runtime helpers and exports from modules
with reactor callbacks, followed by the expanded profile and callback paths.
Each linker name appears once. Registration and runtime helpers added by this
heuristic do not pull in their entire call graphs. Use `--strict` to skip
automatic grouping while keeping normal profile expansion.

Profile roots follow input order, with matches in address order. Expansion visits
direct callees at first encounter, depth first in call-site order. It may
move a later root earlier and include untaken branches. Indirect calls and
external targets are skipped. AArch64 uses B/BL instructions. x86-64 uses
`llvm-objdump` or `objdump` on PATH to decode direct calls and tail jumps.

Verification checks the exact file against the contiguous function prefix of
`__text` or `.text`. Aliases share a position. Leading zero fill is allowed.
For sized ELF functions, only alignment fill can separate adjacent functions.
Mach-O uses `LC_FUNCTION_STARTS` when available. Where sizes are unknown, the
next function start or section end bounds the walk and the reported span.
Verification counts placed and missing names and reports the span in pages
(16 KiB on macOS arm64, 4 KiB otherwise).
A placement mismatch exits nonzero. Callee counts describe distinct reachable
function addresses, including roots called by other functions. `callees_placed`
counts correctly placed targets and `callees_unordered` counts targets absent
from the file. These diagnostics also work on explicitly limited profiles.

For a `build.rs` integration, have the outer build save the first dylib to a
separate path. Set `PRUV_FIRST_LINK` to that absolute path only for the second
Cargo invocation and use this in the macOS branch instead of passing `-C`:

```rust
println!("cargo:rerun-if-env-changed=PRUV_FIRST_LINK");
if let Some(first) = std::env::var_os("PRUV_FIRST_LINK") {
    let order = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("hot.order");
    println!("cargo:rerun-if-changed={}", std::path::Path::new(&first).display());
    println!("cargo:rerun-if-changed=entries.txt");
    assert!(std::process::Command::new("pruv-order").arg("--strict").arg(first)
        .args(["entries.txt", "-o"]).arg(&order).status().unwrap().success());
    println!("cargo:rustc-cdylib-link-arg=-Wl,-order_file,{}", order.display());
}
```
