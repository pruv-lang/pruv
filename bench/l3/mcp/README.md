# MCP stdio check

Verify and compile root.pruv, from the repository root:

```
export PATH="$HOME/.cargo/bin:$PATH"
cd bench/l3/mcp && mkdir -p work
cargo build --manifest-path host/Cargo.toml --target-dir work/host
rustc --crate-name pruv_str --crate-type rlib str_adapter.rs -o work/libpruv_str.rlib
../../../pruvc-rs/target/release/pruvc root.pruv --manifest pruv.json --emit rs -o work/root_gen.rs \
  --rust-extern mcp_host=work/host/debug/libmcp_host.rlib --rust-extern pruv_str=work/libpruv_str.rlib
```

Build products stay in work/. The driver that runs harness.rs against fixtures/server.py with both backends
needs comparison files that are not published.

Dependencies: a release build of pruvc, Rust, Python 3 and Node. MCP_NODE overrides the Node binary (default:
`node` on PATH). MCP_FINGERPRINT_SCRIPT points the harness to fingerprint.cjs.

The harness reads JSON requests on stdin (command, args array, cwd, timeout in
milliseconds) and writes one JSON result per request. Default timeout is 15000.

Transport is implemented in root.pruv and transport.pruv using the standard Process and Loop
operations. They report OS launch failures as code 2. A small host filesystem lookup maps
missing commands to ENOENT; it is subject to a race and to platform limits.
The Node fingerprint invocation lives in the harness, outside host/.
