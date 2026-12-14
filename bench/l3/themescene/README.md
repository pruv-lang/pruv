# Theme scene shadow

This ports all seven exports of Lair `src/logic/theme-scene.ts` at `83dad069e`. The only catalog data needed are the layer names, limits and 26 extension keys. MIME values are never read. The TypeScript oracle runs the three archived files with Node's type stripping. It changes only module specifiers.

## Run

From the Pruv checkout with Python 3, Node 26, rustc and clang 22 available, run

```sh
python3 bench/l3/themescene/run.py --lair "$HOME/Projects/lair" --pruvc "$HOME/Projects/pruv/pruvc-rs/target/release/pruvc" --smoke
```

Set `CLANG` for another clang path. Omit `--smoke` for correctness only. The runner checks shape, archives the oracle in a temporary directory under ignored `work/`, verifies the Pruv source once with `--emit rs --also-llvm`, then links and compares all three Rust harnesses against TypeScript. It does not build the compiler or require Cargo.

## Expected results

6,625 synthetic cases, SHA-256 `fb863e04c5f5b5a6ee766c62c6965590a6b4c7715edec60b87fdff419a6783ff` for each complete stream. Each case also has an independent SHA-256 comparison. A four-byte big-endian length precedes each result in the stream. Encoding compares the entire binary bundle. Decoding compares each ordered path, length and file content, or rejection. The fixture transport is private to the harness.

| Cases | Operation | Examples |
| ---: | --- | --- |
| 5,946 | Extension, entry and path together | Allowed keys, all HTML capitalizations, directory depth, 120/121 bytes, traversal, controls, Hangul, emoji, Greek sigma |
| 6 | Stateful claim sequences | Empty set, case collisions, repeated runs, non-normalized forms and a 1,024-call sequence |
| 483 | Stored scenes | Both layers, every field, earlier motion layers, extra/missing/wrong fields, repeated keys, malformed JSON, numeric rounding, nested data, exact and excessive limits |
| 18 | Encode | Empty files, arbitrary paths, control escaping, Unicode and large payloads |
| 172 | Decode | Invalid UTF-8, BOM, malformed lengths, 16 KiB headers, 32/33 files, 32 MiB payloads, short or trailing bodies, duplicate paths and first-file rules |

## Design and boundaries

- The closure becomes `ScenePathClaims` with a mutable `claim` method backed by a string set. Each scene or bundle starts with a fresh set. The sequence entry `claim_paths` exposes the same state transitions to the judge.
- Text inputs are scalar UTF-8. Full string lowercasing handles expansions and final sigma. The non-Unicode JS entry regex needs only ASCII pairs for H, T, M and L. Accepted paths contain only ASCII, so a byte-length rejection above 120 agrees with the original UTF-16 check. A bare `html` passes the path test and fails the entry test.
- The JSON scanner and quoting logic adapt the paired implementations in `../lairlink`. An explicit stack validates nesting. Preorder tokens preserve duplicate keys for last-value lookup. The grammar gates floating-point parsing. An isolated surrogate escape can become U+FFFD because no recognized key or accepted string value contains non-ASCII. Invalid JSON text is rejected. The structured reader permits the entry at any position. The bundle requires it first.
- Both Rust and Pruv return independent owned file bytes. This lets decoded files outlive the input and be encoded again. The TS subarrays share input storage. Only byte contents and order are judged. A single BOM is stripped from a UTF-8 bundle header. The exact payload consumption check permits checking total bytes before allocating files.
- The scene schema has been stable since its introduction at `51f200c40`. The preceding declarative motion record had a `layers` array. It is rejected. There is no scene version field. All parsing, validation and formatting are in Pruv with zero custom trusted host lines. Inputs and results must fit Pruv's 2^40-byte representation. The encoder's explicit oversize checks return an empty buffer outside this domain.

## Structure

The driver checks 9 type declarations and 26 functions including the mutable method. Signatures, loops and allocation operations are compared per function alongside a manual ownership review. A read vector corresponds to a Rust slice, a moved field replaced with an empty owner to `mem::take`, and the four-byte push to a single slice extension. Proof guards cover range and buffer limits. No language gaps were required.

## Smoke, loaded

macOS arm64, rustc 1.99.1 and clang 22.1.8. Paired median elapsed time relative to hand Rust over ten alternating pairs of 5,000 calls. This includes generated entry bindings and excludes fixture loading and result serialization. The path fixture invokes all three path functions. The only result at or above 1.5x was LLVM path at 1.676x.

| Fixture | Rust output | LLVM output |
| --- | ---: | ---: |
| Path | 1.035x | 1.676x |
| Claims | 1.034x | 1.265x |
| Read | 1.026x | 1.119x |
| Encode | 0.979x | 0.972x |
| Decode | 1.009x | 1.155x |
