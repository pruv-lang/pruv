# Package manifest verdicts

This benchmark ports verdict logic from Lair `8bd72631:src/server/package-manifest.ts`.
The runner checks the full source SHA-256 and the exact bytes outside the four imports and the
`hashFile` body. Node executes the real manifest and layout verifiers over fake filesystem facts
and maps their messages to ordered numeric codes. The judge observes successful hash checks to
recover the partial byte sum when the TypeScript verdict carries only errors.

## Running

From the repository root:

```sh
python3 bench/l3/pkgmanifest/run.py --only cases
python3 bench/l3/pkgmanifest/run.py --only mutants
python3 bench/l3/pkgmanifest/run.py --only perf --rounds 11 --cells M,L
```

The first command verifies and compares hand Rust and Pruv on rs/rust and rs/llvm. The second
writes each text mutant to a temporary directory and requires a verifier rejection or a
changed Pruv verdict. By default the runner executes cases and mutants. Use `--seed` and
`--random` to change the deterministic case stream, and `--mutants a:b` to select a slice.
`--lair-copy DIR` reads the pinned source at `DIR/src/server/package-manifest.ts` instead of
using the local Lair Git repository. The runner needs Node with native TypeScript stripping,
Rust, LLVM tools for the LLVM lane, and the prebuilt Pruv compiler. Set `PRUVC_RS` to override
compiler discovery. Generated sources and executables live in a temporary directory inside
this benchmark and are removed on exit.

`hand/pkgmanifest.rs` and `root.pruv` contain the verdict functions in the same order.
`harness.rs` runs both ports and builds performance inputs outside timed sections. Cell M
uses 3,000 paths for all three timed functions. Cell L uses 30,000 paths for safe-relative
and item checks. The harness alternates the Rust and Pruv runs and emits JSON lines with
median nanoseconds, allocation events per round, and an output check value.

## Host contract and codes

The host supplies UTF-8 strings and filesystem facts, handles filesystem access, JSON parsing
and SHA-256 computation, and renders errors. It clamps integer sizes and modes to i64 and
marks typed item columns with bits 1, 2, 4, 8 for path, size, SHA and mode respectively.
Falsy items have flag 0. Unknown item fields use empty strings or zeros. Only good rows
enter the borrowed-key ledger. Walk inputs contain unique listed and present paths,
in manifest and filesystem traversal order respectively. `prior` is nonnegative.
Indexed path columns are bounded by 576460752303423487 for the encoded arithmetic.
Found facts for absent paths are ignored.

| Phase | Codes in low four bits of `index * 16 + code` |
| --- | --- |
| Items | 1 invalid item, 2 duplicate good path |
| Walk | 3 unlisted present path, 4 listed path absent, 5 different size, 6 different low nine mode bits, 7 different SHA text |
| Layout | 1 missing, 2 non-file, 3 empty file, 4 wrong execution mode, 5 node-pty main points outside |

Items and layout return up to 20 codes. Walk reserves element 0 for the byte sum. It visits all
present files, retaining only the portion of their errors that fits after the host's prior
errors. It then checks listed entries until the combined error cap is reached. If
`prior >= 20`, the result has only its byte-sum element even when the host found errors.
Walk succeeds when `prior == 0`, the result has one element, and that element is nonnegative.

`required_path` returns an owned string for each of 30 slots and the empty string out of range.
The host fills slot 22 by appending the selected node-pty main to its prefix and slot 29
by appending `<platform>/pty.node`. The main selector returns -2 for the default
`lib/index.js`, -1 for an absolute path or a parent segment, and otherwise the byte offset
0 or 2. It strips one leading `./`; the literal `./` selects an empty suffix. The host passes
an empty main when reading or parsing fails or when main is empty or has a different type.
Layout kinds are 0 for missing, 1 for regular files, and 2 for any other entry.
An outside main overrides the facts for slot 22. Only slots 0 and 1 require mode 0755.

## Known differences and gaps

| Row | Behavior and check |
| --- | --- |
| KD-1 | Mismatched columns are a host-input error, outside the TypeScript object API. Each vector verdict has a fixture requiring the exact standalone sentinel `[-1]`. |
| KD-2 | The walk byte accumulator is i64. A negative accepted size or an addition outside i64 returns -1 in element 0, retaining the codes already collected. The overflow fixture feeds two accepted 2^62-byte files, asserts the TypeScript success with bytes at least 2^63, and requires the port's -1 sentinel. The oracle uses exactly represented input sizes for walk fixtures and checks the TypeScript numeric sum against the integer sum where it compares them. |
| LMAPIW-P1 / LMAPJU-G1 | Constant paths use owned strings in both ports for the rs/llvm public return. All slots are judged and sit outside the timing cells. |
| G-1 | Byte walks use u8 bytes and usize positions in both ports. Pruv Vec access uses i64 indexes with `vec_get`; Rust indexes the borrowed columns with usize. |
| LGBK-L1 | Borrowed-key set cost on rs/llvm. PC Linux smoke, Pruv/hand in two runs: `item_errors` M 1.63/1.69x and L 2.09/1.74x, `walk_errors` M 1.65/1.57x. rs/rust from the same source is 0.87-1.41x. Attributed by that contrast, not profiled. Smoke only, owed to REMEAS-n. |

The verifier checks the first missing entry when present is empty, the item and layout
first-error examples, both caps, and the scalar and required-path boundaries.

Contract gap: only boundary properties are proved. Walk codes 3/5/6/7, the byte sum value,
duplicate code 2 and layout codes 2-5 are judged by cases only.
