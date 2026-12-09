# actshape (LMAP-WI)

Action-argument shaping, result detail line and result-note drawing from Lair `f049c81ab` (`/Users/spica4345/Projects/lair`), src/backend/app-actions.ts:

| Piece | Lair lines |
|---|---|
| `compact_params` | `compactParams` 692-704 (`APP_FILLED` 519, the `Object.assign` of `createSessionParams`), `shapeParam` 498-516, `withoutDocRefs` 493-495, `clip` 298, `PARAM_LIST_MAX` 242 |
| `outcome_detail` | `outcomeDetail` 968-971, `outcomeDetailParts` 957-965, `tx` 282 |
| `draw_result_notes` | `RESULT_NOTES` 974, `drawResultNotes` 980-990 |

Not ported (host): `APP_ACTION_ARGS_ENGLISH` (the host passes the table), `createSessionParams(language)` (its JSON text, only for
the create-session action), `isWireText` / `wireLocal` (the host decides the drawn texts), the action registry, `PARAM_DEPTH` /
`PARAM_DEPTH_FULL` (a `depth` argument), the `language` strings other than the two `충돌 파일 N개` / `N conflicting files` texts.

## Shape

- `compact_params(name, params, english, lang, depth, variants, create_session) -> String`: the host passes
  `JSON.stringify(entry.params)` (`properties`, `required`, `variants`), the translation table as a `HashMap<String, String>`,
  `Lang { Ko, En }`, the depth (`<= 12`), the `variants` flag and `Some(JSON.stringify(createSessionParams(language)))` for the
  create-session action. The result is `JSON.stringify(compactParams(..))`: the shaped `properties` (the hidden `requestId`
  dropped for the three request actions, create-session members replacing or appended like `Object.assign`), `required` only when
  something is left, `variants` only when asked and non-empty. Array cut at 40, `description` clipped to 120 after the doc-ref
  removal and the translation, `enum` never cut, nested records shaped one depth lower (dropped at depth 0).
- `outcome_detail(result, lang) -> Option<String>`: the first of `message` / `error` / `reason` that is a string (an empty one wins),
  trimmed, whitespace runs squeezed to one space, clipped to 160 units, plus the conflict count text, joined with ` · `.
- `draw_result_notes(result, drawn) -> String` with `Drawn { note: Option<String>, notice: Option<String> }`: a drawn `*I18n`
  member is removed and its field set in place (or appended, note first); a non-object result comes back unchanged.
- JSON in/out: one pkgs/json tape read per call (hand: the same tape `Node` reader), raw values copied as the token / container
  text span, strings decoded only for a `description`, key names and the detail text.

Copied read-only: the ghissues / ghreview tape reader (`read_tape` / `decode` / `key_is`), cardargs `space_width` /
`trim_start` / `trim_end` / `units_over` / `units_prefix` / `clip` / `without_doc_refs`, pageshrink / actsent `push_quoted`.
New in this piece: `shape_node` (the recursive tape walk, one measure over depth and kind), `keep_of`, `holds_record`,
`put_raw_list`, `compact_body`, `squeeze_all`, `detail_of`, `draw_doc`.

Pruv differences from hand (GAPS): tape spans re-checked at run time (LMAPVP-G2); `Drawn` is passed `ref` and its members
inspected by `match` helpers (`Option<String>` fields); one self-recursive `shape_node` instead of two mutually recursive
functions; guards `len(x) > 100000000` before `clip` / `squeeze_all` to discharge their `requires` (never reached).

## Known differences (spec judge in judge.mjs)

- KD-1 the host passes `JSON.stringify(value)` text, so every number token, string escape and key order is canonical by
  construction (integer-like keys first, no repeated key) and a raw copy re-stringifies to itself.
- KD-2 no `__proto__` key and no lone surrogate in any input.
- KD-3 a clip never splits a surrogate pair (JS would keep a lone high surrogate; the port stops before the pair). The judge
  drops a case whose answer holds a lone surrogate and prints how many (244 of 12313 at seed 1).
- KD-4 the create-session members are not integer-like keys (`Object.assign` would put them first).
- KD-5 `params.properties` is an object, `required` / `variants` are arrays when present (JS throws otherwise; the port gives
  `{"properties":{}}` for an unparsable or bad root).
- KD-6 `Drawn` is `Some` exactly when the `*I18n` member is wire text (the judge derives it from the pinned `isWireText`;
  its `wireLocal` stub returns the text in `args.d`, or the empty text); texts and parameters are under 16 MiB, `depth <= 12`
  (a `requires`; Lair uses 3 and 12), nesting within the pkgs/json limit (128).
- `outcomeDetail`'s final `clip(.., 300)` cannot cut: a detail is at most 160 units, ` · `, and the conflict text.

## Run

```
python3 bench/l3/actshape/run.py [--lair-copy DIR] [--seed 1 --random 10000] [--only cases|mutants|perf] [--k 3 --rounds 3]
```

`--lair-copy DIR` holds `src/backend/app-actions.ts` and `src/shared/i18n/wire.ts` from `f049c81ab` when no Lair checkout is at
`$LAIR_REPO` (default `~/Projects/lair`). Both back ends use the same hand types (`--rust-bindings`, K14 stage A), one
`harness.rs` serves hand, rs/rust and rs/llvm.

Cases (seed 1, 10000 random): 1313 fixed + 10000 random, 11069 judged (244 dropped by KD-3): P 4975, D 3389, N 2705, 0 differences
on hand, rs/rust and rs/llvm. Mutants: 39, all killed by the cases (none survives, none only by the verifier).

## Smoke (performance, smoke only; owed to REMEAS-n)

PC Linux (linuxrun slot 1), `python3 bench/l3/actshape/run.py --only perf --k 9 --rounds 3`, alternating lane order, medians.
Time ns / allocs / peak live heap B per round (hand / rs/rust / rs/llvm):

| cell | hand | rs/rust | rs/llvm |
|---|---|---|---|
| compact_params M (1e4 calls, 40 properties x 4 levels, 160-entry table) | 1038889851 / 6970000 / 171930 | 1145942818 / 6930000 / 239009 (1.103x) | 1621747918 / 6990000 / 272961 (1.561x) |
| compact_params L (1000 calls, 8 properties x 13 levels, depth 12, 104-entry table) | 52410633 / 440000 / 87748 | 62460205 / 436000 / 122058 (1.192x) | 76200309 / 441000 / 139722 (1.454x) |
| outcome_detail S (1e6 calls of a 200-byte reply) | 1329018812 / 8000000 / 1293 | 1059127206 / 6750000 / 2335 (0.797x) | 1243950056 / 5750000 / 2132 (0.936x) |
| draw_result_notes M (1e4 calls of a 64 KiB reply) | 293626125 / 50000 / 66669 | 399202286 / 20000 / 67181 (1.360x) | 393424914 / 20000 / 67181 (1.340x) |

Max RSS: hand 2457600 B, rs/rust 2457600 (1.000x), rs/llvm 2695168 (1.097x). Every cell over 1.0x has a GAPS row
(LMAPWI-P1..P3); `compact_params M` on rs/llvm is over 1.5x at K=9 (not noise) and its cause is in LMAPWI-P1: the llvm entry
takes the `HashMap<String, String>` table as a `Vec<[i64; 4]>` and Pruv rebuilds a string map from it on every call (160
inserts per call; `pruv_strs_map_insert`, `pruv_raw_alloc_v3`, memset are in the llvm sample profile only, 23% of the on-CPU
samples in allocation / map / memmove against 13% on rs/rust), where rs/rust and the hand read the host `HashMap` in place.
`outcome_detail S` is faster than the hand on both back ends (the hand allocates 8 `String`s per call, Pruv 6.75 / 5.75).
