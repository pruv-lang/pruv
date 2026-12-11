# LMAP-AHU utterance energy median

`medianLevel` selects the upper middle of the retained microphone energy levels. Its caller is
Lair `src/renderer/dictation.ts:580`. The judge executes the complete `medianLevel` export from
`src/renderer/voice-gate.ts:52–58` at revision `1f721b8cbb1aa173a92073f4153a8ff3426b502e`.
Both source modes check the complete file SHA-256 before extracting the export.

```text
4ca9c92104ef4f10bec2e4dab404480603d273b6df7e71211b7fb1b20d2b37c0
```

## Contract and structure

The offset is signed and clamped at zero. Offsets at or beyond the length, and empty input,
return positive zero. For a nonempty suffix, preserve the input and pick index `k / 2` after
a stable numerical sort, where `k` is the retained length. The comparison domain is finite
nonnegative `f64` levels, safe integer JS offsets and lengths below `2^31`. The length bound
keeps JS `count >> 1` equivalent to division by two on nonnegative integers. Signed zeros compare
equal, so a zero selected from a nonempty suffix retains its sign. The comparison orders NaNs
after numbers to give the sort callback a total ordering over its input type. NaNs and infinities
are outside the median domain.

| Function | Hand Rust | Pruv source and proof boundary |
| --- | --- | --- |
| `median_level` | Borrows `&[f64]`, clamps the `i64` offset, checks for an empty suffix, and converts the remaining start to `usize`. `levels[start..].to_vec()` makes one owned suffix copy. Stable `sort_by` reorders the owned buffer. The return indexes the upper middle as a `usize`. | The read `[f64]`, signed offset, empty branch, native positions, suffix copy, comparator sort and `f64` return occur in the same order. `copy(subview(...))` borrows the bounds checked against the original input. `Vec<f64>` is the required local for R-6z2-5. The input domain and empty and singleton guarantees are in the public signature. The explicit assertion expresses the middle index obligation. |
| `numeric_order` | Borrows the `f64` values from stable `sort_by`. Uses numeric comparisons and orders unordered operands by their NaN status. Returns Rust `Ordering`. | Reads the `f64` values, tests the same comparisons and NaN statuses, and returns the signed comparison result required by R-6z2-5. It has no effects and no parameter precondition. |

For `k` retained samples the work is a `k`-element copy, `O(k log k)` sorting time and `O(k)`
auxiliary storage. The host supplies the borrowed input and signed offset and consumes the scalar
result. Oracle loading, fixture transport and bit comparisons are judge operations.

R-6z2-5 supplies a length-preserving permutation, so the judge checks rank from the original
suffix by counting strictly lower elements and selecting the corresponding equal element in
original order. This covers both tie rank and the selected bit pattern without sorting again.
No rank conclusion is drawn from the Pruv permutation contract. Empty and singleton contracts
compare IEEE numeric values, and the judge also distinguishes the bit patterns of `+0.0` and `-0.0`.

## Reproduction

Run from the Pruv root with a release `pruvc`, Rust, Node with `stripTypeScriptTypes` and, for a
successful generated LLVM build, clang through `tests/llvm_lto.py`.

```sh
LAIR_REPO=/path/to/lair python3 bench/l3/uttermedian/run.py --show-entries
python3 bench/l3/uttermedian/run.py --lair-copy /path/to/pinned-tree --show-entries
```

`--lair-copy` expects the full blob at `src/renderer/voice-gate.ts` under the supplied folder.
The Git mode reads the object directly and allows an unrelated Lair working-tree state.
The default seed is `0x6a485531`, with 25 fixed plus 20,000 generated inputs. `--seed` and
`--generated` control fixtures, `--compiler` or `PRUVC_RS` selects the release compiler, and
`--hand-only` runs the oracle, independent hand implementation and mutations. Pruv compilation
verifies bodies and uses `--trust-callers` on this checked fixture domain. Temporary files go
under `/tmp/ahu_uttermedian_*` and are cleaned when the judge exits.

The fixtures include the offset witnesses, empty and singleton suffixes, odd and even lengths,
ties and signed zeros, ascending and descending inputs, fractional and extreme finite levels,
and a 4,096-element prefix before a one- or two-element suffix. Each comparison checks the
result and the complete original slice as hexadecimal binary64 words. The fixed witnesses
`upper-middle` and `skip-prefix` distinguish lower, averaged and omitted-slice results. The
in-place sort returns the right scalar for `upper-middle`, and the original slice check detects it.

Node v26.4.0 produced byte-identical Git and copy fixture streams across all 20,025 cases.
The fixture stream SHA-256 was `1a4f448ec063adeb4e2057bc1373cabac1f08890b31b48b17ef598ae0f8cc373`.
On PC Linux x86-64 with rustc `1.99.1 (58cf8f9c3 2026-10-13)`, the independent hand Rust
matched every comparison. The mutations changed these numbers of complete fixture outputs.

| Mutant | Fixed witness | Differing rows |
| --- | --- | ---: |
| Lower median | `upper-middle` returned 2 instead of 7 | 5,223 |
| Average middle | `upper-middle` returned 4.5 instead of 7 | 5,205 |
| Omit suffix | `skip-prefix` returned 4 instead of 2 | 6,383 |
| Sort input in place | `upper-middle` returned 7 and modified the suffix | 10,436 |

## Native compiler checks

PC Linux ran the copy-mode judge with both Pruv backends at base `2b28104bd3cdb9a65aea6466b5d633ce1009f67c`.
The release `pruvc` binary SHA-256 was `59a55260f32769894297ede6a56d8e78996efef97f0e24550635c538acfc11a1`.

| Lane | Exact entry | Independent copy and comparator probes |
| --- | --- | --- |
| rs/rust | `type/type_mismatch` at `root.pruv:22:30`, `expected Vec<f64>, found [f64]` | Both verified and emitted Rust |
| rs/llvm | `type/type_mismatch` at `root.pruv:22:30`, `expected Vec<f64>, found [f64]` | Both verified and emitted LLVM |

The exact function hits the type boundary where R-6g-6 and R-6g6-2 produce an owned `[f64]`
from the borrowed suffix and R-6z2-5 requires a mutable `Vec<f64>` for comparator sorting. Both
backends reject the same binding. The function remains in that form. This blocks all 20,025
native comparisons in each generated lane and the exact function's end-to-end proof.

The two probes in `repro/` isolate the compiler behavior on either side of the rejected binding.
`copy_suffix.pruv` verifies the empty and singleton guarantees and the `k / 2 < k` assertion
after a nonempty suffix copy. Rust emits one `.to_vec()` on the proved subview and an elided
index check (`generated.rs:27–29`). LLVM calls `pruv_copy` on the suffix pointer with the retained
length (`generated.ll:116`). R-6z2-5 preserves `k` through the comparator sort, so the same index
bound applies after sorting. `comparator_sort.pruv` independently verifies that an in-range
selected element comes from the original finite pair.

- The copy probe exposes the existing LMAPAHA-G1 entry shape on both backends. SPEC §7 and
  R-6z1-7 require the representation check at the borrowed boundary even under `--trust-callers`.
  Rust emits `levels.len() > 1u64 << 40` at `generated.rs:36` and LLVM emits `icmp ugt i64 %n0,
  1099511627776` at `generated.ll:139`. Hand Rust starts with the offset clamp and empty check.
- The Rust sort probe still calls stable `sort_by`, with an adapter that dereferences both
  borrowed elements, calls `numeric_order(f64, f64) -> i64`, and compares the result with zero
  (`generated.rs:78,100`). The hand callback directly returns `Ordering` from borrowed elements.
  This difference is visible in emitted Rust. Its optimized machine-code cost is unmeasured.
- The LLVM sort probe directly calls the `f64` comparator with two LLVM `double` values and an
  `i64` result (`generated.ll:245`). It emits the R-6z2-5 insertion-run and bottom-up merge paths
  with 4 KiB of stack scratch and a separate heap path for larger input (`generated.ll:191,367–368`).
  Hand Rust uses the standard-library stable sort, with its own run traversal and scratch policy.
  The pair probe confirms LLVM emits these paths for `f64`. Its two elements fit the insertion
  path, so this is emission evidence for the merge and scratch paths.

The exact-entry rejection leaves the smoke gate closed, so allocation counts, peak heap,
maximum RSS and timings are unmeasured. The PC judge's scratch directory was
`/tmp/ahu_uttermedian_8v_dkfs8`, managed by the runner's temporary-directory context.
