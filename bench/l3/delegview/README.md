# Delegation view shape (delegview)

Pinned Lair commit `f049c81ab`, files `src/remote/phone-shapes.ts` and `src/shared/i18n/wire.ts` (the judge checks both sha256 sums and asserts every cut line).

| Port | TypeScript lines |
| --- | --- |
| `delegation_of`, `Delegation` and its member records | phone-shapes.ts 448–465 (`delegationOf`) |
| private `push_extras` (contract 2 members), `put_num`, `pick_*` | phone-shapes.ts 387–420 (`delegationExtrasOf`), 313–317 (`pickSet`), 319 (`TARGET_KEYS`) |
| `RunStatus`, `push_run_status`, `push_status_label`, `cut`, `first_line`, `push_first` | phone-shapes.ts 160–162 (`RUN_STATUS`), 37 (`cut`), 39–42 (`firstLine`); copied read-only from `bench/l3/phonequeue` |
| `push_write` and the write records (`Write`, `Attempt`, `Op`, `WriteFile`, …) | phone-shapes.ts 323–384 (`writeFileOf`, `putScrubbed`, `writeOpOf`, `writeOf`); copied read-only from `bench/l3/delegwrite` |
| private `put`, `put_i18n`, `push_arg`, `is_wire_text`, `WireText`, `ArgVal` | phone-shapes.ts 44–52 (`put`, `putI18n`), 1187–1189 (`scrubWireArgs`); wire.ts 39–46 (`isWireText`) |
| private `scrub` and its byte scan, `space_at`, `units`, `hex_digit`, `push_escaped`, `lit`, `text_val` | copied read-only from `bench/l3/phonetext`, `bench/l3/jsonkeep`, `bench/l3/phonequeue` |

`delegation_of(item, has_write, write, contract)` returns the `JSON.stringify` text of the Lair object, keys in Lair's insertion order, in one pass into one reserved `String`. Contract 1 lowers `command` / `check` / `write` to `research` and leaves the contract 2 members out.

The host keeps the record field types of `src/shared/delegation-types.ts` (and `start-choice.ts`): text fields arrive as UTF-8, counts as integers, enum fields as their names, `*?: true` flags as `bool` (false is absent), `costUsd` as JS `String(n)`, and each `*I18n` value after the `typeof` reads of `isWireText` (the port decides the empty key, the key length and the argument types). A status text that is none of the seven names arrives as `RunStatus::Other(raw)`. `startChoice` arrives built in the interface order of `start-choice.ts`, because Lair writes that object as stored.

| Shape | Reason |
| --- | --- |
| `Delegation { resolved_by, has_filled, filled }` instead of `Option<Resolved { Vec }>` | `Option<R { Vec }>` and an `Option<record>` holding a `Vec` are refused (GAPFIX11-D1, LMAPPLAN116-G1). Hand Rust uses the same shape. |
| `has_write` + `write: Write` are separate entry params | A `Write` field in the entry record is refused (LMAPPLAN116-G1, j1g); the param is accepted (j1h). Hand Rust has the same params. |
| `RunStatus::Other(raw)` beside the seven names | The open `RUN_STATUS[status] ?? status` case; a fieldless enum plus `status_raw` is refused (j1g). |
| `ExitCode { Absent, Signal, Code(n) }` | `exitCode !== undefined` with `null` written as `null`. |
| `costUsd` as `Option<String>` | There is no f64 on rs/llvm (LG-26); `finite` reads the text. |
| `WireText { has_args, args }`, `Attempt { has_*, … }`, `Write { has_ops, ops }` | `Option<Vec<_>>` in an entry record is refused (GAPFIX11-D1). Same in hand. |
| `WOutcome::Applied(at, attempt_id, op_id)` with `outcome_by` beside it | LMAPWD-G1. Same in hand. |
| `push_*` name writers instead of `-> &'static str` | A `-> ref str` result without a `from` list is refused. Same in hand. |
| Writes stop at 2^39 bytes (`lit`, `text_val`, …) | These guards prove the push bounds without per-element requires. The judged range never reaches them. Same in hand. |

## Known differences

| Row | What differs | Judge handling |
| --- | --- | --- |
| KD-TN1 | `cut` slices at UTF-16 units. Inside a surrogate pair Lair keeps a lone surrogate (`JSON.stringify` writes `\udXXX`); Pruv texts are UTF-8 and write U+FFFD there. | The judge runs a spec lane (`toWellFormed`) next to the raw Lair lane; rows where they differ carry the tag `KD-TN1` and the port is compared with the spec lane. Every other row must agree with Lair. |
| KD-OP | A status text that is a name of `Object.prototype` (`constructor`, …) | Not generated: `RUN_STATUS['constructor']` is a function in Lair, which the typed status never holds. |

The contract gives `delegation_of` a result at least `len(id) + 8` bytes long; the requires bound each top-level text and list to 1e6 for the capacity reserve.

With Node type stripping, Rust, Clang, and an existing `pruvc-rs` binary:

```sh
cd bench/l3/delegview
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf` to select a check. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Omitting `--lair-copy` reads the pinned files with `git show` in the local Lair checkout. Generated files go in `work/`. The smoke perf cells are `delegation_of_S` (contract 1, short error, 1e6 calls), `_M` (contract 2, every extra, 20 handoffs, a 40-file write, 1e4 calls) and `_L` (64 KiB error, 500 handoffs, 200 calls).
