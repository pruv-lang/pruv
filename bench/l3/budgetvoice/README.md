# Budget display and speech text

The hand Rust and Pruv ports run against these Lair pieces at commit `8bd72631`.

| Pinned source | Lines | Port entries |
| --- | --- | --- |
| `src/logic/budget-display.ts` | 19–23 | `budget_shown_minutes` |
| `src/logic/budget-display.ts` | 30–50, 53–55 | `budget_parts`, `budget_default_size` |
| `src/renderer/speech-text.ts` | 7, 10–12 | `speech_lang_of_text` |
| `src/renderer/speech-text.ts` | 15–17, 20–22, 25–27 | `speech_lang_of_ui`, `speech_lang_for_notice`, `speech_lang_of_setting` |
| `src/renderer/speech-text.ts` | 29–50, 53, 55 | `speech_text`, `speech_hint`, `ko_voice_probe` |

The minutes implementation comes from [Pruv isotime](../isotime/root.pruv) and
[hand isotime](../isotime/hand/isotime.rs), including the hand parser and its supporting
functions. The Pruv build resolves `mod isotime;` through `--lib bench/l3/lib`.

Each budget row contains kind, used, has-limit, limit and hint. Kinds 0–7 are time,
delegations, commands, reviews, checks, tools, failures and retries. Visible rows
precede hint rows. Default size 0 means unlimited and 1 means one batch. Language
0 means Korean and 1 means English. Speech items 0–6 are code skipped, table
skipped, link, image, input notice, failure notice and sample.

Both implementations reserve 40 integer slots in one vector. The compiler rejects
whole-value updates of `inout Vec<i64>` parameters and entry snapshots using `old`
on them. Both `push_row` helpers take and return the same vector by value, preserving
its allocation through all pushes. The Rust byte walkers use `u8` and `usize`;
three-byte code points are decoded into `u16`. Pruv uses `i64` for these operations.

`root.pruv` has one function with no hand counterpart, `hangul_spec`. A contract
cannot expand `decode_three` because it has a `requires`, so this contract-only
predicate spells out the same test and `hangul_at` proves it returns the same
answer. Nothing calls it at run time.

## Run

From this directory, using Node with native TypeScript type stripping, Rust, clang
and the existing rs compiler:

```sh
python3 run.py --only cases --lair-copy DIR
python3 run.py --only mutants --lair-copy DIR
python3 run.py --only perf --rounds 3
```

Set `PRUVC_RS` to select a prebuilt compiler and `CLANG` to select the LLVM object
compiler. By default (no `--lair-copy`) the runner reads the pinned lines with
`git -C /Users/spica4345/Projects/lair show`. `DIR` is a copy of the two pinned
files under their `src/` paths, for machines without that checkout. It checks each expected block at its
original location and counts its occurrences before assembling the Node modules.
`--seed` sets the random seed and `--random` sets the samples per entry. Case mode
compares hand Rust and each generated port with the Node specification on the same
inputs. Mutant mode counts verifier rejection or a judge mismatch on each backend.
Perf mode alternates the lanes for text L, budget parts tiny and hint M smoke cells.

## Known differences and contracts

- KD-1 follows [isotime](../isotime/README.md). The specification changes
  `Date.parse` to `isoParse`, which accepts the supported four-digit date and
  timestamp forms. The runner reports differences from host parsing separately.
- Minutes and parts require active milliseconds within ±2^48 and now within
  ±8.64e15 ms. Counters and limits passed through the TypeScript judge are safe
  JS integers. Rust strings represent valid UTF-8.
- The parts contract fixes the exact row count and every kind position. Default
  size, UI and setting contracts fix the exact result. Text contracts pin short
  inputs and the eight Hangul range edges. Notice contracts fix the result for
  an empty reply. Node checks arbitrary Hangul detection, JS trim-only replies,
  budget payloads and minute values beyond those contracts.
- Speech text requires language 0–1 and item 0–6 and proves exact content, as does
  the probe. Hint contracts prove exact UTF-8 byte lengths. Both hint builders
  return an empty string when terms exceed 2^40 minus 23 bytes, keeping each
  reserved capacity and append within Pruv's string bound. Node checks
  interpolation content.
- Existing compiler gaps are LMAPFM-P1 (vector reservation), LMAPHB-P1 and
  LMAPHC-P1 (LLVM cross-object inlining), LMAPFN-P1 (string builder lowering),
  and LMAPEV-P1 (byte-walk lowering). LMAPIQ-G2 is the solver timeout after
  the final `string_push_str`; both hint builders put that append in a tail helper.
