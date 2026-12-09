# Browser approval projections (browserappr)

Pinned Lair commit `dc75b4738`, files `src/remote/phone-shapes.ts`, `src/shared/i18n/browser.ts` and `src/shared/schedule-lists.ts` (the judge checks the three sha256 sums and asserts every cut line).

| Port | Source lines |
| --- | --- |
| `browser_summary_of(a, lang)` | phone-shapes.ts 774–783 (`browserSummaryOf`); the 11 `browser.approval.*` strings of browser.ts (ko 5–8 18 20–24 26, en 1055–1058 1068 1070–1074 1076) |
| `browser_approval_parts(a)` | phone-shapes.ts 786–802 (`browserActionOf`) and 808–820 (`browserApprovalOf`, the members after `summary`); schedule-lists.ts 27 (`BROWSER_ORIGIN_SCOPES`) |
| `browser_waits_of(ws)` | phone-shapes.ts 823–832 (`browserWaitsOf`) |
| private `cut`, `first_line`, `put`, `scrub` and text helpers | phone-shapes.ts 37–46, 1185–1213; copied from `bench/l3/phonetext` (LMAP-TN) and `bench/l3/engview` (LMAP-WR) |

`browser_summary_of` returns `Option<String>` (None for any kind but browser-origin / browser-handoff; the host overwrites `summary` with the text). `browser_approval_parts` writes the `JSON.stringify` text of the members `browserApprovalOf` adds after `summary` (`url`, `tabId`, `handoffNext`, `scope`, `browserAction`, `scopes`), keys in Lair's insertion order, in one pass into one `String`; it writes `""` for any other kind. `browser_waits_of` writes the array text.

| Shape | Reason |
| --- | --- |
| The 11 strings are written into the builder by `push_*` functions (`lit`), hand Rust returns `&'static str` | A literal `-> ref str` result is refused (borrow_signature): gap LMAPWS-G1. |
| `BAction.files` is `Option<Files { items }>`, not `Option<Vec<_>>` | GAPFIX11-D1 / PLAN-120 b4. A present empty list still prints `"files":[]`. |
| Vec elements go through read-param helpers (`push_file(move o, vec_get::<FileInfo>(items, i))`) | LMAPWM-G1b; it matches hand `&items[i]`. |
| `rect` arrives as host `rect_json: Option<String>` (the `JSON.stringify` of the picked x / y / width / height) and is written raw as the last member | The host owns the number text. |
| `handoffNext` is the flag `handoff_agent` | Lair only ever writes `'agent'`. |
| Enum variants `UnknownRisk`, `UploadOp`, `NoSection`, `OtherKind` | `Unknown`, `Upload` and `None` are reserved words or clash with `Risk::Upload`. |
| Writes stop at 2^39 bytes | Same guard as the other L3 ports; the judged range never reaches it. |

Host (not ported): `approvalBaseOf`, `approvalOf`, `turnOf`, the `more.browser` tests, `browserText`'s language pick, the `rect` stringify.

## Known differences

`cut` ends a text at 200 / 150 UTF-16 units. A cut inside a surrogate pair keeps a lone surrogate in Lair and writes U+FFFD in UTF-8; the spec lane is the well-formed text (`toWellFormed`) and the row is tagged `KD-TN1`. Nothing else differs.

```sh
cd bench/l3/browserappr
python3 run.py --rounds 5
```

Without `--lair-copy` the judge reads the pinned files with `git show dc75b4738:<path>` from `~/Projects/lair` (set `LAIR_REPO` to move it). `--lair-copy DIR` reads a checkout whose three files must match the pinned sha256 sums. Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf`. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Generated files go in `work/`. Smoke perf cells: `summary_S` (origin, 1e6), `parts_M` (full browser-action, 1e5), `summary_M` (handoff, 4 KiB reason, 1e5), `waits_L` (2000 waits, 100).

## Mutants

`run.py` carries 85 text mutants of `root.pruv`.
