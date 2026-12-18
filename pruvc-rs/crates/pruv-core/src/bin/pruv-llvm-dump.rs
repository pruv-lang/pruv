//! Usage: pruv-llvm-dump [--no-verify] [--trust-callers] [--budget N] FILE...
//! Writes exactly one line (UTF-8, ending with \n) per file to stdout, in order.
//! After parse+check (the verifier is not run), the gen_llvm result is emitted as {"bindings", "ir"}, and errors as {"error"|"internal"|"adapter_error"}.
//! Each line is flushed immediately: even if one file overflows the stack and aborts, the lines of earlier files remain.

use pruv_core::dump::{run_codegen, DumpBackend};

fn main() {
    run_codegen(DumpBackend::Llvm);
}
