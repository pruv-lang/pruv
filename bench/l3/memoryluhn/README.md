# LMAP-AHQ — common-memory Luhn check

Lair commit `1f721b8cbb1aa173a92073f4153a8ff3426b502e`,
`src/shared/common-memory.ts:28–38`, called at lines 62–65. Full source blob
SHA-256: `9fa111d7fbf49edb5fe02eeecd992a9e362847c18e81cff63ed572fa65ba33b0`.

The host matches candidates, removes separators, and supplies the resulting
13–19 ASCII digits. The kernel borrows those bytes and returns one boolean.
It traverses from right to left with a native-size index, leaves the last
digit unweighted, and alternates the double-and-subtract-nine step. The loop
decrements a positive cursor before indexing. Its invariant bounds the running
sum by nine times the number of digits visited, at most 171. Two additional
invariants prove that all zeros pass and leading zeros followed by one fail.
The kernel takes O(n) time and O(1) space with no allocation or copy.

The judge extracts the declaration from the SHA-256-checked blob and removes
its TypeScript signature annotation. It checks 98 fixed rows and 20,000
synthetic rows from xorshift32 seed `0xa4d9118c`. Each seed pair has an
independently constructed final check digit and a one-digit corruption. The
fixed cases cover all seven lengths, both leftmost parities, repeated digits,
and both outcomes of the doubled-digit threshold. Mutants use four exact
edits to the extracted declaration and must each disagree with the oracle.

Run from the Pruv root with a release compiler:

```sh
python3 bench/l3/memoryluhn/run.py --lair /path/to/lair --show-entries
python3 bench/l3/memoryluhn/run.py --lair-copy /path/to/pinned/tree --show-entries
```

The copied tree must contain `src/shared/common-memory.ts`. The release lanes
keep proof checking enabled and use `--trust-callers` only for inputs already
restricted to the requires domain. The existing public borrowed slice guard
(LMAPAHA-G1, SPEC §6b and §7) is the first condition to inspect before measuring.

## PC Linux release result

The JS oracle, hand Rust, verified Rust and verified LLVM agreed on all
20,098 rows. The first witnesses for the left-aligned and double-check-digit
mutants were `double-four-13`. The omitted subtraction failed on
`double-five-13`, and the inverted remainder test failed on `zeros-13`.

Both verified bodies retain the hand scan and use the proof to remove the
index check. The Rust entry checks `digits.len() > (1u64 << 40)` before the
body, and LLVM's typed entry compares its borrowed length to `1099511627776`.
This is the existing LMAPAHA-G1 structure difference. It gates timing and
memory measurements.
