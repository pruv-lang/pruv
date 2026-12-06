# Limit windows and Codex counters

The source is Lair commit `8bd72631`. The port covers
`src/renderer/limits-view.ts` lines 15–25, 41, 43, 45, 48–62, 65 and 69–73,
and `src/backend/codex-engine.ts` lines 26, 211–228 and 331–339. The judge
asserts the exact pinned snippets line by line before stripping TypeScript
syntax and evaluating them in Node. It also pins the usage object's shape
helper for the reference. No Lair modules are loaded. Keep the two source
files under the ignored `lair-copy/` directory or pass `--lair-copy DIR`.

## Host boundary

- Window IDs are borrowed strings. Their order indices are `0..3` for
  `five_hour`, `seven_day`, `primary`, and `secondary`, with `-1` for every
  other ID. The label result has a code and an integer `n`. Codes `0..8`
  mean labeled, five-hour, weekly, daily, days, hours, minutes, secondary
  and primary. The host encodes missing minutes as zero and supplies JS
  safe integers for present minutes. The scope wrapper and translations
  stay with the host.
- The host computes `floor(percent * 1_000_000)` for finite percentages
  whose scaled values fit in i64. Level codes `0..2` mean ok, warn and
  danger. The host retains percentage formatting.
- The host parses and supplies integral milliseconds in the inclusive JS
  Date range `[-8640000000000000, 8640000000000000]` and maps missing or
  unparseable times to `None`. Reset string truthiness is independent of
  parsing. Text codes `0..4` mean passed-stale, passed-unchecked,
  used with reset time, used with reset text, and used alone. The host
  supplies the clock and formats the dates and text.
- Each window array call borrows three equal-length slices of at most
  1024 entries. The host assigns scope ranks in its `localeCompare`
  order, sharing a rank for collation ties and using the empty string for
  missing scopes. The sort returns indices. The top selection returns
  the first live maximum in the preferred scope group, or `-1` if none
  are live. The host represents missing limits with empty slices and
  missing account kind with an empty string.
- Usage input is classified by the host. Usage kinds `0,1,2` mean absent,
  object, other. Field kinds `0,1,2` mean missing/null, safe integer, invalid.
  A negative safe integer is rejected by the port. The output record
  has status `0` for none, `1` for success, and `2..5` for bad object,
  input, output and cached errors in that order. Success returns the two
  counts and `-1` for missing cached input. Every other status has fields
  `0,0,-1`. Object reads and WireError rendering belong to the host.
- Version input is UTF-8 of at most 16384 bytes. The optional version
  record holds nonnegative major, minor and patch numbers. Its minimum is
  the triplet `[0,153,0]`.

## Known differences

| ID | Port behavior and spec judge |
| --- | --- |
| KD-MICRO | Floor-scaled integers can merge nearby percentages. The judge checks that two distinct floats at and just above 80 share the warn bucket. It also checks the adjacent float below each level boundary. In the top-window collision row the source selects window 1 and the integer spec selects window 0 by the first-on-ties rule. |
| KD-SATURATE | Each parsed decimal component saturates at 9007199254740991. JavaScript Number can round large components or produce infinity. The judge pins expected saturated triplets, checks additional generated oversized values with BigInt, and also checks comparison against Lair's minimum. For any minimum whose components are all strictly below the cap, every saturated component still compares greater than its minimum component. |
| KD-ZERO | The integer usage record represents both zero signs as 0. The judge identifies source results containing negative zero and checks their integer representation. |

Both ports use a stable indirect insertion sort with reserved output
capacity, as in the earlier `clipgroup` index sort. Equal keys stay in
input order. The top selection makes a single pass with no allocation.
The other kernels borrow strings or take scalar values. Version parsing
walks borrowed UTF-8 bytes with ASCII digit tests and no allocation. After
a failed start, every suffix of the same first digit run would end at the
same byte and face the same separators and following runs. Skipping the
rest of that run therefore preserves the first regex match. Lookahead
does not consume later candidate starts. The judge covers failures followed
by successful matches and competing matches.

Rust uses `u8` bytes and `usize` offsets. Pruv uses the same borrowed byte
view with its native i64 indices. The sort uses Rust's vector APIs and
Pruv's reserve, push and replace primitives. LLVM's generated
`PruvOwned<i64>` exposes the same result through `as_slice()`. The harness
borrows that slice directly, as it does for Rust's Vec.
`run.py` checks normalized source tokens for structural parity.

The initial Pruv `window_label_code` used signed operands with `%` and `/`.
Verification returned `verify/div`, “cannot prove divisor > 0 and dividend
>= 0 in crate::window_label_code”. Both ports now use Euclidean arithmetic.
A remainder of zero and the quotient of an exact division are identical
under the JS and Euclidean rules, including negative multiples. Contract
expressions retain mathematical `%` and `/` because the builtins
in contracts reported `type/effect_in_contract`,
“rem_euclid is not allowed in contracts”. Both backends verify and build.

## Contracts

The top-window contract pins the choice: `-1` exactly when every window has
passed, otherwise a live window from the unscoped group when one is live,
with the maximum value in its group and no earlier equal value. The sort
contract states only the result length and index range. Permutation, order
and ties are checked by the Node judge (LMAPJR-V1 family). The version
contract pins the five-byte `d.d.d` case and the component ranges; match
position in longer text is checked by the judge.

`sort_by_key` and `sort_by` are not in the language yet (SPEC P19-2), so
both ports write the indirect insertion sort by hand. Window lists are
short in Lair; the 1024-entry cell only shows the quadratic walk in both.

## Running

Use Node with `node:module.stripTypeScriptTypes`, Python 3, rustc, and a
prebuilt `pruvc-rs`. The LLVM lane also needs Clang.

```sh
node judge.mjs --lair-copy lair-copy
PRUVC_RS=/path/to/pruvc python3 run.py
PRUVC_RS=/path/to/pruvc python3 run.py --only cases --seed 9 --random 1000
PRUVC_RS=/path/to/pruvc python3 run.py --smoke --rounds 2
```

The default verifies and builds rs/rust and rs/llvm, checks both lanes
against the judge, and runs six mutants on hand Rust and rs/rust. A
proof rejection or a wrong judge result kills a Pruv mutant. The
`--only` values are `judge`, `hand`, `cases`, `mutants`, `rust`, `llvm`
and `perf`. Set `RUSTC`, `CLANG` or `NODE` to select tools.

Smoke uses 16 and 1024 windows for sort M and L, a long UTF-8 prefix for
parse M, and 16 windows for top M. Both implementations are linked into
the same runner for each backend. The runner alternates measurement order
per round and reports median ns/call, allocations and reallocations per
call, and a shared checksum. Input decoding and the full sort digest run
outside timing. Both sort lanes fold the result length and endpoints
inside timing.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 5.4-7.8 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | sorted_windows M | 0.754 (0.737-0.783) | at or under hand |
| rs/rust | sorted_windows L | 0.728 (0.727-0.732) | at or under hand |
| rs/rust | parse_version M | 0.928 (0.922-0.931) | at or under hand |
| rs/rust | top_window M | 0.932 (0.930-0.956) | at or under hand |
| rs/llvm | sorted_windows M | 0.925 (0.896-0.934) | at or under hand |
| rs/llvm | sorted_windows L | 0.823 (0.821-0.831) | at or under hand |
| rs/llvm | parse_version M | 1.123 (1.116-1.129) | over hand in every run |
| rs/llvm | top_window M | 0.933 (0.914-0.983) | at or under hand |
