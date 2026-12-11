# macOS bridge-host argument matching (LMAP-AHM)

The caller supplies the complete `ps` argument line, the install path and the
executable path. The predicate checks the literal executable root first, then
the executable and bundled script at the start of the argument line. The
separator and any character immediately after the script must be ASCII space,
unless the script ends the line. Repeated slashes, spaces and non-ASCII path
characters are compared literally. Process inspection and Linux or Windows
argument parsing belong to the caller.

The Rust and Pruv bodies borrow all three UTF-8 strings. Each uses bounded byte
comparisons in the same order and a final byte check. The worst case is linear
in the total input byte length. The body allocates no temporary strings and
copies no path segments. The contract specifies the complete Boolean result.

Run `python3 bench/l3/macbridgeargs/run.py --lair <checkout>`. For a source
copy, use `--lair-copy <directory>` with the original file at
`src/desktop/update/bridge-host.ts`. The runner validates the complete blob
before extracting declarations and checks 18 fixed and 20,000 seeded cases
(seed `0x6713a9fb`) against the original JavaScript. It also checks four
mutants. `--show-entries` displays the generated entry bodies.

The public length guard is LMAPAHA-G1. In addition, LLVM's dynamic
`eq_range` uses a short byte loop for lengths below four and `memcmp`
otherwise (SPEC §5 and R-6b-4). The hand and generated Rust sources express
one slice equality per range. Timing and memory measurement require zero
structural differences.
