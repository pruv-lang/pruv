# Update view and settings meta projections (updview)

Pinned Lair commit `dc75b4738`, files `src/remote/phone-shapes.ts` and `src/shared/i18n/wire.ts` (the judge checks both sha256 sums and asserts every cut line).

| Port | TypeScript lines |
| --- | --- |
| `update_view_of(u)` | phone-shapes.ts 1766–1791 (`updateViewOf`); the brief's line numbers were a few lines off, the judge pins the real ones |
| `settings_meta_parts(m)` | phone-shapes.ts 1723–1764 (`settingsMetaOf`): the `engineLogins` pick 1730–1740, the `sync` view 1742–1752, the `about.update` replace 1753–1760 |
| private `put`, `put_i18n`, `scrub`, `scrub_args`, text helpers | phone-shapes.ts 44–52, 1187–1213; wire.ts 39–46; copied from `bench/l3/delegview` |

`settings_meta_parts` returns the JSON text of the three projected members only (`engineLogins`, `sync`, `update`, in that order, each only when Lair keeps it). The host splices them into the cloned settings object; `clone(settings)` and the other members are not ported. `update` is written only when `about_has_update` and the update value exists.

Each entry writes the `JSON.stringify` text of the object the phone gets, keys in Lair's insertion order, in one pass into one reserved `String`. Enum fields arrive as names and are written through small name writers. `disabledReasonI18n` / `errorI18n` are written only when the plain text next to them is present, as in Lair.

| Shape | Reason |
| --- | --- |
| `Meta.sync`, `Meta.update` as `Option<record>` fields (not top-level parameters) | Option records as entry parameters are still refused (LMAPPLAN119-G1, rechecked with the fresh pruvc in Step 0); nested fields compile (GAPFIX-19). |
| Counts are `usize`, release is `i64` | `u32` counts are not available (LMAPWB-G1). Judged inputs stay within 2^53-1. |
| Writes stop at 2^39 bytes | The guards prove the push bounds without per-element requires; the judged range never reaches them. Same in hand. |

## Known differences

None. The scrub chain counts UTF-8 bytes where Lair counts UTF-16 units, but it never cuts text, so the judge's spec lane and the Lair lane agree on every case.

```sh
cd bench/l3/updview
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf`. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Generated files go in `work/`. Smoke perf cells: `update_view_of_S` (idle, 1e6), `_M` (200 notes, 4 KiB reason/error with paths, 1e4), `_L` (2000 notes, 64 KiB notes, 100), `settings_meta_parts_M` (20 logins, 200 devices, an update, 1e4).

## Mutants

`run.py` carries 61 text mutants of `root.pruv`. `meta_update_gate` (the `about_has_update` gate before `m.update`) is left out on purpose: in every Lair state an `about.update` value implies the key is present, so `Some(update)` with the flag off cannot occur and the mutant is equivalent over the judged domain. The gate stays because the host passes both.
