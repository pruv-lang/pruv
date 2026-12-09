# Phone list row (phonerow)

Status: LMAP-WY done (7634 cases, 0 unexplained differences on rs/rust and rs/llvm, 368 KD-TN1 rows; 86/86 mutants killed; 1416 of the cases are fixed inputs random generators rarely make: control characters in every text field, empty lists, flag-only rows). Notes: `work/lmapwy/NOTES.md` (not in git). Smoke perf only: 1.41-1.54x, GAPS LMAPWY-P1/P2.

Pinned Lair commit `dc75b4738`, files `src/remote/phone-shapes.ts` (`cut` 37, `put` 44–46, `putI18n` 49–52, `ROW_STATUS` 64–67, `statusText` 177–180, `rowOf` 182–242) and `src/shared/i18n/wire.ts` (`isWireText` 39–46). The judge checks both sha256 sums, asserts the cut lines and runs the exact lines as Lair (types stripped with `stripTypeScriptTypes`).

| Port | Source |
| --- | --- |
| `row_of(row: ref Row, rev: ref Rev, cleared: bool) -> String` | phone-shapes.ts 185–242: one pass writing the `JSON.stringify` text of the `rowOf` object, keys in the TS write order |
| `summary_text`, `push_status`, `push_status_name` and the kind / approval / terminal name writers | `cut` (37), `ROW_STATUS` (64–67), `statusText` (177–180) and the enum names of `ROW_PREVIEW_KINDS`, `ApprovalMode`, `EngineTerminalState` |
| `put`, `put_or_null`, `bool_val`, `put_i18n` | `put` (44–46), `putI18n` (49–52; no scrub branch, `rowOf` never sets `scrubArgs`) |
| private `width`, `units`, `cut` | copied from `bench/l3/phonetext` (LMAP-TN) as `bench/l3/browserappr` has them |
| private writer (`hex_digit`, `push_escaped`, `lit`, `text_val`, `uint_val`) | copied from `bench/l3/updview` (LMAP-WP) / `browserappr` |
| `WireText { key, has_args, args }` and `put_i18n` | `bench/l3/delegview`; the host runs `isWireText`, so `is_wire_text`, `finite` and the `Other` arg arm are not here |

| Shape | Reason |
| --- | --- |
| `Row` takes `status: Status` (8 values: `TurnStatus` plus `idle`) | With `'idle'` every status has a `ROW_STATUS` text, so `?? status` is unreachable. A `ref Status` param is refused (`type/borrow_signature`, LMAPPLAN106-G1), so the enum is a field of the borrowed `Row`. |
| `origin: Origin { NotWorktree, Unregistered, Project(id) }` plus `origin_name`, `project_id` plus `project: Listed { NoNames, Missing, Known(name) }` | The host does the two `names` lookups (`names?.get(origin)`, `!names` / `!names.has(id)` / `names.get(id)`). |
| `marks: Vec<Mark>` field in the entry record | GAPFIX20-E1 (per-call conversion on rs/llvm). |
| `Option<WireText>` with `args: Vec<WireArg>` and `has_args` | `Option<Vec<_>>` in an entry record is refused (GAPFIX11-D1); a number arg arrives as its JS `String(n)` text (GAPFIX16-S4). |
| Status / kind names are `match` arms that write into the builder | A literal `-> ref str` result is refused (LMAPWS-G1). |
| `uint_val` writes nothing past `i64::MAX` | The judged range never reaches it (LMAPWD-G2). |

Host (not ported): the `names` lookups, `isWireText`, the `Json` object, building `RemoteRow`. Integer-like WireText arg names (JS reorders them) are not generated.

## Known differences

`cut(…, 200)` of the summary keeps a lone high surrogate in Lair when the cut falls inside an astral pair; the port writes U+FFFD (KD-TN1). The spec lane is the `toWellFormed` text of the Lair answer and the row is tagged `KD-TN1`. Nothing else differs.

```sh
cd bench/l3/phonerow
python3 run.py --rounds 5
```

Without `--lair-copy` the judge reads the pinned files with `git show dc75b4738:<path>` from `~/Projects/lair` (set `LAIR_REPO` to move it). `--lair-copy DIR` reads a checkout whose two files must match the pinned sha256 sums. Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf`. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Generated files go in `work/`. Smoke perf cells: `S` (bare row, 1e6), `M` (every optional field, 6 marks, 1e5), `M2` (cleared / unregistered / missing mix, 1e5).

## Mutants

`run.py` carries text mutants of `root.pruv`; each edit must match one fragment.
