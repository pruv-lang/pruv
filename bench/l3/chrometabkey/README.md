# Chrome tab routing key

This benchmark compares Lair `fc7754176` at
`src/desktop/browser/chrome/tab-id.ts:4,8–15` with independent hand Rust and
proof-checked Pruv on the Rust and LLVM backends. The judge checks the
whole-file SHA-256 before executing the TypeScript cut.

`is_chrome_tab_id` checks only the prefix. `parse_chrome_tab_id` checks the host's
string-type observation, finds the last colon, applies ECMAScript whitespace
rules to test whether the browser ID is empty, and requires a canonical ASCII
decimal in the JavaScript safe-integer range. A success owns an exact copy of
the original browser ID. The inputs are borrowed UTF-8 strings. Three fixed
oracle-only witnesses with isolated UTF-16 surrogates have no representation
in that input type.

| Shape | Hand and Pruv |
| --- | --- |
| Predicate | Borrowed string, short-circuit length and prefix comparison |
| Last delimiter | Backward byte scan returning an optional byte index |
| Browser nonemptiness | Short-circuit scan of Unicode scalar values |
| Decimal grammar | Empty and zero decisions, then ASCII digit scan |
| Parse | Type and prefix guard, borrowed cuts, integer conversion and safe-integer guard, one owned allocation on success |

The contracts check the prefix, slice boundaries and delimiter byte, and
the input guard and safe range of a successful parse. Fixture comparisons
cover the complete result. The judge exercises four mutations of the pinned
source using named witnesses. The harness compares 37 fixed plus 20,000
seeded inputs per lane. The fixed and seeded inputs include 18,786
predicate comparisons and 20,037 parse comparisons at the default seed.

Run from the repository root with Node supporting
`node:module.stripTypeScriptTypes`, an optimized Pruv compiler, Rust and Clang.

```sh
python3 bench/l3/chrometabkey/run.py --lair-copy /path/to/oracle
python3 bench/l3/chrometabkey/run.py --only perf --rounds 9
```

The copy must contain `src/desktop/browser/chrome/tab-id.ts`. Without a copy
the runner reads the pinned blob from `LAIR_REPO` (default `~/Projects/lair`).
`PRUVC_RS` can select a compiler other than `pruvc-rs/target/release/pruvc`.
