# Phone approval view and answered-by (actview)

Pinned Lair commit `dc75b4738`, files `src/remote/phone-shapes.ts`, `src/shared/i18n/wire.ts` and `src/logic/answered-source.ts` (the judge checks all three sha256 sums and asserts every cut line).

| Port | Source lines |
| --- | --- |
| `app_action_of(a)` | phone-shapes.ts 684–750 (`appActionOf`) with the constants at 682–683 |
| `answered_by_of(a)` | phone-shapes.ts 671–676 (`putAnsweredBy`), answered-source.ts 4 and 13–18 (`answeredSource`) |
| private `put`, `put_i18n`, `is_wire_text`, text helpers | phone-shapes.ts 44–52; wire.ts 39–46; plan constants 78, 79, 94, 107 |

`app_action_of` returns the `JSON.stringify` text of the object the phone gets, keys in Lair's insertion order, written in one pass into one reserved `String`. The writer state is a small record (`Wr`: the text, a `truncated` flag and a `clipped` flag). Enum fields (`SStatus`, `PState`, `AFrom`) arrive as enums. i18n arrays travel from the host as JSON text (`*_json`) and are written in place; `WireText` (key and args) is written by Pruv.

`answered_by_of` returns `Option<String>`: the JSON text `{"by":"pc"}` or `{"by":"device","deviceId":...,"name":...}`, or `None` when nothing is written. `name` is always a string (`""` when Lair has none), as the code does.

## Shapes

| Shape | Reason |
| --- | --- |
| `targets: Option<Targets { items: Vec<Line> }>` and `Chain.path: Vec<Line>` (one-field record `Line { text }`) | `Option<Vec<String>>` and a bare `Vec<String>` inside an entry record are refused (GAPFIX11-D1, `type/foreign_owned_type`, PLAN-121 a1/a4/a7). Hand Rust keeps `Option<Vec<String>>` and `Vec<String>`; the harness converts at the boundary. Step `preview: Vec<String>` inside `Vec<Step>` inside `Option<Plan>` compiles as is. |
| `Wr` writer state with take/return | A record returning `{out, clipped}` fails `foreign_move` / `foreign_borrow` and there is no `inout String`. `invariant len(out) <= 549755813888` keeps the push bounds provable. |
| `app_action_of` carries no `ensures len(result) >= 2` | Not provable through the `Wr` state; see NOTES. |
| Counts are `usize` | `u32` counts are not available (LMAPWB-G1). Judged inputs stay within 2^53-1. |

## Out of the judged range (hand and Pruv agree; Lair differs)

- A count above `i64::MAX` writes no digits (`string_push_int` takes `i64`; LMAPWD-G2).
- A text that must be clipped but is longer than 1e6 bytes writes `""` (`cut` domain).
- `KD-TN1` is also tagged for a lone surrogate that is not cut (the judge normalises with `toWellFormed()`); the judge's `spec` lane is Lair after that normalisation.

## Known differences

`KD-TN1`: `cut` counts UTF-16 units like Lair, but when the cut falls inside a surrogate pair Lair keeps a lone surrogate (`JSON.stringify` writes it as `\udXXX`) and Pruv writes U+FFFD. The judge's spec lane models Lair, and the cases that hit this are reported as known differences, not failures.

```sh
cd bench/l3/actview
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf`. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Generated files go in `work/`. Smoke perf cells: `app_action_of_S` (plain approval, 1e5), `_M` (30-step plan, 2000), `_L` (40 steps, 1000 targets, 100), `answered_by_of_S` (1e6).

## Mutants

`run.py` carries 60 text mutants of `root.pruv`. `step_preview_gate` (the guard before the preview loop) is left out on purpose: an empty preview writes nothing either way, so the mutant is equivalent.
