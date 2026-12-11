# LMAP-AGT browser relay modifiers

`modifiers_of` ports the relay's modifier selection for pointer down, move and up,
and for the Space and named-key or shortcut paths. The browser supplies the four
event flags and the local and current host Mac flags. The port compares the
platforms and owns selection, order and allocation. The host maps each enum
variant to its protocol string in the returned order.

The oracle is `src/renderer/browser-relay-input.ts:20–29` at Lair
`8dd71329923844de248a3b5fe9bb167ccb9ba07f`. Both source modes validate SHA-256
`951842c6641fcf4c1200e445f700f5c0553dcce0a09a52e2cad960b21abbff46` on the
complete blob before Node strips types from the extracted helper.

## Judge

Run with a release `pruvc`, Rust, Node providing `stripTypeScriptTypes`, and the
LLVM tools used by `tests/llvm_lto.py`.

```sh
python3 bench/l3/relaymodifiers/run.py --lair-git /path/to/lair --emit-dir /tmp/agt_emit
python3 bench/l3/relaymodifiers/run.py --lair-copy /path/to/pinned/tree --emit-dir /tmp/agt_copy_emit
```

The copy tree must contain the complete original source at the repository-relative
path above. The runner uses the release compiler at `pruvc-rs/target/release/pruvc`
by default. `PRUVC_RS` or `--compiler` can select a different release build.

The judge first enumerates all 64 flag combinations. With seed `0xa674112b`, it
then simulates 20,000 events in a repeating sequence of pointer down, two pointer
moves, pointer up, Space and a named key. The stream carries modifier state through
the gesture, restricts Space to its original key branch, alternates the host
platform every event and periodically changes the simulated local device.

All outputs are compared as ordered arrays of protocol strings, including empty
arrays. The unchanged helper supplies the expected output. Three independently
mutated helpers test that the corpus detects a reversed platform comparison,
an unconditional swap and sorting the mapped strings.

## Structural comparison

The hand and Pruv source bodies start an empty owned vector of fieldless enums.
Both make the platform comparison after the Shift guard and append under separate
Shift, Ctrl, Alt and Meta guards. They append at most four elements and have no
source-level scans or copies. On different platforms, Ctrl appends Meta and Meta
appends Control, with Alt between them when all three are held.

Use the compiler artifacts retained by `--emit-dir` to inspect the emitted vector
creation, append paths and result transfer. The judge prints the public Rust
enum's size and alignment. All three lanes expose one-byte elements on the
judged PC. The generated Rust body pushes directly into its output vector.
The LLVM entry uses R-6e-22 and R-6p-21's eight-byte element tag internally.
Its Rust binding maps those internal enum elements to the one-byte public
enum when it returns the vector. This extra conversion closes the timing gate.
