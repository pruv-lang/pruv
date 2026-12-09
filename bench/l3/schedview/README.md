# Schedule view shape (schedview)

Pinned Lair commit `473016308`, files `src/remote/phone-shapes.ts` and `src/shared/i18n/wire.ts` (the judge checks both sha256 sums and asserts every cut line). Both files are identical at `f049c81ab`.

| Port | TypeScript lines |
| --- | --- |
| `schedule_run_of` (one run entry) | phone-shapes.ts 1546–1571 |
| `schedule_of` (the schedule view: repeat, GitHub filter, runs, local state, stop rule) | phone-shapes.ts 1574–1622 |
| private `cut_val`, `put`, `put_i18n`, `push_arg`, `is_wire_text`, `pick_*` | phone-shapes.ts 37, 44–46, 49–52; wire.ts 39–46 |

`schedule_of(view)` returns the `JSON.stringify` text of the Lair object, keys in Lair's insertion order, in one pass into one reserved `String`. `schedule_run_of(run)` does the same for one run.

The host passes what Lair computes outside the cuts: `start_json`, `engine_any_tier`, `picked`, `failure_unseen`, and the four `wireLocal` texts (`precheck_text`). Pruv decides the precheck branch (`precheckFail`, a non-empty `errorTail`, a wire-text `errorI18n`, then the four texts).

| Shape | Reason |
| --- | --- |
| `Repeat` enum with scalar payloads only; GitHub filter flattened into `View` (`gh_branch`, `gh_has_labels`, `gh_labels`) | Payloads with `Option<String>` / `Vec<String>` are refused (LMAPPLAN106-G1/G2); a record field `Vec<String>` beside an `Option` is refused (LMAPPLAN117-G1); `Option<Vec<_>>` is refused (GAPFIX11-D1). Hand Rust uses the same shape (LMAPWL-G1). |
| `AutoResult::Fine` instead of `Ok` | `Ok` / `Err` are reserved names. |
| Writes stop at 2^39 bytes | Guards that prove the push bounds. The judged range never reaches them. Same in hand. |

## Known differences

| Row | What differs | Judge handling |
| --- | --- | --- |
| KD-TN1 | `cut` slices at UTF-16 units. Inside a surrogate pair Lair keeps a lone surrogate; Pruv texts are UTF-8 and write U+FFFD there. | The judge runs a spec lane (`toWellFormed`) next to the raw Lair lane; rows where they differ carry the tag `KD-TN1` and the port is compared with the spec lane. Every other row must agree with Lair. |
| LMAPWD-G2 | A count above `i64::MAX` writes nothing in Pruv; the hand writes it. | Not generated. |

One mutant is not in the list: `precheck_tail` (`has_text` to `some_str` on `error_tail`). It is equivalent under the host contract: the host sends no `precheck_text` when `errorTail` is empty.

```sh
cd bench/l3/schedview
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure|cases|mutants|perf`. `PRUVC_RS` / `CLANG` select compilers. Generated files go in `work/`. Smoke perf cells: `schedule_run_of_S`, `schedule_of_S`, `schedule_of_M` (GitHub repeat, 10 labels, 50 runs), `schedule_of_L` (64 KiB prompt, 2000 runs).
