//! Usage: pruv-rust-dump [--no-verify] [--trust-callers] [--proven-entries] [--budget N] [--manifest PATH] FILE...
//! Writes exactly one line (UTF-8, ending with \n) per file to stdout, in order.
//! G4b: with --manifest PATH (applies to every FILE of the call) the package graph is loaded first; a manifest error is the
//! line {"error": <diag>} for every FILE, otherwise each FILE is loaded with load_program_with_manifest.
//! After parse+check (the verifier is not run), the gen_rust result is emitted as {"rs"}, and errors as {"error"|"internal"|"adapter_error"}.
//! Each line is flushed immediately: even if one file overflows the stack and aborts, the lines of earlier files remain.

use pruv_core::dump::{run_codegen, DumpBackend};

fn main() {
    run_codegen(DumpBackend::Rust);
}
