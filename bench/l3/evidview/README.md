# Evidence shapes (evidview)

Pinned Lair commit `473016308`, files `src/remote/phone-shapes.ts` and `src/shared/i18n/wire.ts` (the judge checks both sha256 sums and asserts every cut line).

| Port | TypeScript lines |
| --- | --- |
| `evidence_of` (request evidence: sources, cites, unknown, dropped counts, skipped, web) with private `web_evidence_of`, `doc_loc_of` | phone-shapes.ts 1215–1264 |
| `evidence_open_of` (stored excerpt, location, match flag) | phone-shapes.ts 1309–1316 |
| `replace_preview_of` (files with matches, skipped, truncated) | phone-shapes.ts 1322–1331 |
| `replaced_of` (per-file counts, skipped with optional line) | phone-shapes.ts 1334–1339 |
| private `put`, `put_i18n`, `put_i18n_list`, `scrub_wire_args`, `scrub`, `is_wire_text` | phone-shapes.ts 44–46, 49–52, 55–62, 1185–1213; wire.ts 39–46 |

Each entry returns the `JSON.stringify` text of the Lair object, keys in Lair's insertion order, in one pass into one reserved `String`. `scrub` and the writer helpers are copied from `bench/l3/delegview` (LMAP-WJ).

The host passes what Lair computes outside the cuts: the typed records, a `fooI18n` value after the `typeof` reads of `isWireText` (a `WireText` record, or a slot `Null` / `Text` / `Bad`), and `has_web` plus the `Web` record. Pruv decides the empty key, the key length, the argument value types, the list length, "every" and "some" of `putI18nList`, truthy checks (`error`, `reasonText`, `truncatedReason`, `omitted`, `notes`, `skipped`) and the `dropped` key order.

| Shape | Reason |
| --- | --- |
| `Loc` enum with scalar and `String` payloads | A `Loc` inside a record is accepted. |
| `has_web` + `web: Web` entry params; `has_omitted_i18n` / `has_notes_i18n` flags beside `Vec<Slot>` | `Option<Web>` holds Vecs (GAPFIX11-D1). |
| `Slot { kind, text }` record instead of a `Vec` of a payload enum | A `Vec` of a payload enum as a record field is refused (LMAPPLAN117-G2); a record with `Vec<String>` beside siblings is refused in some positions (LMAPPLAN117-G1). |
| `SearchStatus::Fine` instead of `Ok` | `Ok` / `Err` are reserved names. |
| Element functions (`push_source`, `push_slot`, `slot_code`, ...) take the element as a read parameter | Same as hand (`slot_code(s: &Slot)`): a read parameter is a borrow, so `slot_code(vec_get::<Slot>(slots, i))` copies nothing. Binding a payload straight out of `vec_get(...).field` also compiles since GAPFIX-20 (LMAPWM-G1b). |
| Writes stop at 2^39 bytes | Guards that prove the push bounds. The judged range never reaches them. Same in hand. |

## Known differences

| Row | What differs | Judge handling |
| --- | --- | --- |
| KD-TN1 | A cut inside a surrogate pair keeps a lone surrogate in Lair. No cut in this port slices a string, so no row differs. | The judge keeps both lanes and tags any difference; none occurs. |
| LMAPWD-G2 | A count above `i64::MAX` writes nothing in Pruv; the hand writes it. | Not generated (counts stop at 2^53 - 1). |

Not generated: `dropped` keys in another order than searches, sources, cited; `sourceReadOf`, `projectRelative`, `sourceListOf`, `documentViewOf`, `projectsOf` (PLAN-118, host).

Equivalent mutants left out of the list: `slots_ok` without the `has` test (an absent list is also shorter than a non-empty raw list and has no "some"), and a `Bad` slot in the writer (the checker refuses it first).

```sh
cd bench/l3/evidview
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure|cases|mutants|perf`. `PRUVC_RS` / `CLANG` select compilers. Generated files go in `work/`. Smoke perf cells: `evidence_of_S/M/L`, `evidence_open_of_S`, `replace_preview_of_M`, `replaced_of_S`.
