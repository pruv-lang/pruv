# Chat reference field decisions

This ports the pure chat reference field decisions from `src/renderer/chat-ref-field.ts` at Lair `8bd72631`. The Node judge checks lines 17–98 against the pinned file line by line and executes the selected declarations with Node's TypeScript type stripping.

| Lair declaration | Source lines | Port |
| --- | --- | --- |
| `sameSpans` | 40–41 | `same_spans` |
| `pickNumber` | 44–49 | `pick_number` |
| `visibleTitle` | 54 | `visible_title` |
| `toVisible` | 57–75 | `visible_numbers`, `visible_value`, `visible_spans` |
| `shift` | 78–88 | `shift_plan` |
| `compareRegion` | 91–98 | `compare_region` |

`splitChatRefs`, marker creation, the class, and the DOM stay in the host. The judge injects generated pieces and a marker function. The raw string includes `@[` for any reference. The port consumes parsed pieces with parallel columns. The host supplies one label per reference after number selection. A known match reuses its host label. Number results contain `[known index or -1, number]` for each reference. Span results contain `[start, end]` in UTF-16 units.

Malformed parallel shapes return false for `same_spans` and an empty output for the visible entries. Kind 1 selects a reference and kind 0 selects text. `visible_value` checks each append against Pruv's maximum string length of 2^40 bytes. `visible_spans` caps the number of pieces at one million to bound the sum of per-piece units within i64. The number planner bounds the combined length of the used, known-number and kind columns to cover its owned scratch vector. The positive search checks at most the original input length because a list of that length cannot contain every positive integer up to length plus one.

`shift_plan` emits `[code, start, end]` per row, with 0 for kept before the edit, 1 for moved after it, and 2 for lost. The end comparison takes precedence even when both conditions hold. The entry requires equal column lengths and edit coordinates in 0 through 10^12. If a moved row would overflow i64, its original offsets are emitted with code 2. The judge covers that out-of-domain row separately from the JavaScript oracle, which uses double-precision numbers.

The port copies `space` and `next` unchanged from [chat_ref.pruv](../../l0/chat_ref.pruv). Title normalization collapses maximal JavaScript whitespace runs that include CR or LF and preserves literal brackets and backslashes. The Rust byte walks use u8 bytes and usize indexes. Both implementations retain UTF-8 and count a four-byte character as two units, advancing past its three zero-contribution continuation bytes. The explicit room check gives the verifier a byte-length bound for the count (LG-24, LMAPFR-G2). The ASCII singleton region contract pins the result where the prover has an explicit byte-class fact.

The region calculation reuses the unit counts of the whole shared prefix and suffix when computing both string lengths. It clamps the suffix after the high-surrogate match. For example, comparing `😀` with `😁😀` gives `{a: 1, b: 1, ins: 2}`. The high surrogate at the head shares a character with the byte-aligned suffix of the shorter string. The suffix therefore contributes only its low surrogate to the result. The judge includes exhaustive pairs of strings through length two over a small alphabet plus randomized common-head/common-tail pairs.

| Gap row in `work/lgapplan/GAPS.md` | Effect |
| --- | --- |
| LMAPDT-G2 | Set membership across the population loop is outside the proof. The contract pins the range and empty-input result, and the judge checks the selected number. |
| LG-24 / LMAPFR-G2 | The verifier lacks per-byte UTF-8 validity facts. The judge checks Unicode unit counts and split-surrogate behavior. |
| LGOWNOUT-L1 | LLVM entries with a vector of records containing owned fields remain an open gap. This port takes parallel columns as specified. |
| LMAPFA-G1 | This compiler rejected passing a string column element directly to `string_push_str`. The append uses an explicit borrowed `ref str`, matching the borrowed Rust binding. |

The structure stage compares function names and order, branch and loop counts, and explicit allocation and insertion sites. The differential stages compare hand Rust and both Pruv backends against Node. The mutation stage accepts proof rejection or a judge mismatch as a kill. The performance stage reports median timings for a dense number set, a large shift, a long common head and tail, and medium visible value and spans calls. It uses prebuilt inputs and has no timing threshold.

From this directory, use Python 3, Node 26, Rust, Clang, and a built `pruvc-rs` release compiler. `PRUVC_RS` can point to the compiler explicitly. The runner only uses existing tools. With a local Lair checkout, omit `--lair-copy` to extract the pinned file with Git. Else supply a directory holding the pinned `src/renderer/chat-ref-field.ts`.

```sh
python3 run.py --lair-copy /path/to/pinned/lair
python3 run.py --only structure
python3 run.py --only cases --lair-copy /path/to/pinned/lair
python3 run.py --only mutants --lair-copy /path/to/pinned/lair
python3 run.py --only perf
```

Generated files go under `.scratch/` in this directory.
