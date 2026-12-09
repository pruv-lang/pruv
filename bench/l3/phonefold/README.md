# Folded app-action approval (phonefold)

Pinned Lair commit `dc75b4738`, file `src/remote/phone-shapes.ts` (the judge checks its sha256 and asserts every cut line).

| Port | Source lines |
| --- | --- |
| `fold_of(a, status, lang)` | phone-shapes.ts 855–934: the folded `app-action` branch of `approvalBaseOf` (summary, command, reason, details) |
| private `plan_fold`, `chain_fold`, `single_fold` | the `plan` / `chain` / else arms of that branch (LMAPWJ-V1: one fn per arm) |
| private `plan_step_line`, `plan_preview_keep_size`, `plan_preview_lines`, `keeps_line`, `phone_command_text` | 84–92, 94–113, 120–136, 142–158 |
| private `cut`, `first_line`, text helpers | 37, 39–42 (copied from `bench/l3/phonetext`) |

`fold_of` returns `Fold { summary, command, reason, details: Option<String> }`, the four texts the Approval object carries for an `app-action` card. The surrounding Approval object (`id`, `status`, `itemId`, `answeredBy` ...) is the host's. `wireLocal` (the localized step problem / result) is host side: the host writes the localized text into `problem` / `result` before the call. A missing `appAction` arrives as a default `AppAction` (the same three lines as `info === undefined`). Input types are the `bench/l3/actview` types.

## Shapes

| Shape | Reason |
| --- | --- |
| `targets: Option<Targets { items: Vec<Line> }>`, `Chain.path: Vec<Line>` | `Option<Vec<String>>` / `Vec<String>` in an entry record are refused (GAPFIX11-D1). Hand Rust keeps the plain types; the harness converts. |
| each arm builds `lines` (command first line, `n_reasons` reason lines, phone lines) and calls `finish` | `reason` is `lines[1..=n_reasons]` joined, `command` is `phone_command_text(lines)`; one `Vec<String>` instead of a reason copy. |
| the plan arm is split into small functions (`plan_text`, `plan_command`, `plan_reasons`, `plan_details`, `plan_phone_lines`, ...) | one large function did not verify in 10 minutes (LMAPWZ-G1); hand Rust has the same split. |
| `ucap`, dead `len(x) <= 1000000` guards | elements of a `Vec<String>` carry no length fact (LMAPKI-C1); the guards never fire inside the judged range. |

## Out of the judged range (hand and Pruv agree; Lair differs)

- A text over 100000 bytes reads as `""` (`lim`); only the first 100000 preview lines, path names and targets of a step are read.
- A preview line over 1e6 bytes is skipped (phonetext precedent).
- A count above `i64::MAX` writes no digits (`string_push_int` takes `i64`; LMAPWD-G2).
- `KD-TN1`: a cut inside a surrogate pair gives U+FFFD in Pruv and a lone surrogate in Lair; the judge's spec lane is the well-formed text.

```sh
cd bench/l3/phonefold
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure|cases|mutants|perf`. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Smoke perf cells: `fold_of_S` (single action, 1e5), `_M` (30-step plan, 2000), `_L` (40 steps with 60 preview lines each, 100), `_C` (chain with a 200 name path, 1e4).

`run.py` holds 76 source mutants; each must be rejected by the verifier or change a judged case.
