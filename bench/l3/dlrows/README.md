# Download rows (LMAP-IE)

The hand Rust and Pruv ports use Lair commit `dc75b4738` (LMAP-ZE; the judged
text is the same as at `8bd72631`, two table lines moved).

- `src/desktop/browser/downloads.ts` lines 14–19, 55–56, 67–82, 160–180, 182,
  185–207, 217–233, and 279–321 (`control`).
- `src/renderer/browser-library.ts` lines 84–93, 254, 259–270, 336, 338–343, and
  345–354.
- `src/shared/preview-tab.ts` lines 268 and 279 define the state and action order.

`judge.mjs` pins each range by line numbers and sha256 and executes the text read
from the pinned file; no Lair source line is stored here.

The host supplies type and presence flags, Electron observations, and file access
outcomes. It retains the source record values, emits notifications, and localizes
labels.

## Shape

| Lair value | Port type |
|---|---|
| download state / action text | `DownloadState` / `DownloadAction` (an unknown state is `None`; the host rejects other unknown texts) |
| `typeof` / finite / sign of a number | `NumberKind` |
| `readEntry(value)` or `null` | `read_entry(ref RawEntry) -> Option<Entry>` |
| `totalOf` or `undefined` | `Option<i64>` |
| done event text | `FinishEvent` |
| which refresh notification fires | `Option<Notice>` |
| `control` result and reason | `control_code(ref ControlFacts) -> ControlVerdict` |
| row button list | `row_buttons(ref RowFacts) -> RowButtons` |
| state label key | `StateLabel` |
| byte count that is not an integer | `bytes_text(None)`, rendered `invalid` |
| scope map of entries | `enforce_limits(Vec<DlRow>, target, per_scope, total_max) -> Vec<usize>` |

Rows are grouped in scope insertion order. `DlRow.scope` is an interned scope
index and `DlRow.id` an interned (scope, original ID) key (`i64` because
`HashSet<usize>` is not yet accepted). The result holds original row indexes in
drop notification order. `DlRow.started` is an order-preserving key: integer
timestamps pass directly; a column that can hold fractional nonnegative
timestamps is encoded as IEEE 754 binary64 bits read as signed integers, with
both signed zeros encoded as zero. A call takes at most 1,048,575 rows.

Pass a valid UTF-8 URL when `url_string` is set. URL length counts UTF-16 units.
The byte formatter accepts counts in the safe JS integer range and renders
anything else as `invalid`. Below 1 KiB it returns the number for the
localization placeholder.

`run.py` prints a structure check first: hand Rust and `root.pruv` have the same
functions, in the same order, with the same branch and loop sequence.

```sh
python3 bench/l3/dlrows/run.py
python3 bench/l3/dlrows/run.py --only structure
python3 bench/l3/dlrows/run.py --only mutants
python3 bench/l3/dlrows/run.py --only perf
```

The runner uses Node 22.13 or newer, Rust, the Pruv Rust compiler, and Clang for LLVM. Set
`PRUVC_RS` to a compiler built from this tree to reuse a release build. By default
it builds one offline in temporary storage under this directory. It reads the
pinned source from the checkout in `LAIR_REPO` (default `~/Projects/lair`).
On Linux without a Lair checkout, append `--lair-copy /path/to/copy` to use a
directory containing the three pinned files at their original `src/…` paths.
The judge checks the pinned source before evaluating it with host fakes.

Smoke measurements alternate the hand and generated runners per round. They
remain provisional until a quiet REMEAS run.

## Perf (PC Linux, REMEAS-7, K=5)

History: these figures were taken on the `8bd72631` port, before the LMAP-ZE
re-shape.

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with the harness's default round count; WSL 1-min load 0.9-1.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | enforce_limits L | 0.880 (0.863-0.902) | at or under hand |
| rs/rust | row_buttons M | 0.998 (0.995-1.000) | at or under hand |
| rs/rust | bytes_text M | 0.712 (0.659-0.743) | at or under hand |
| rs/rust | read_entry M | 1.023 (0.844-1.110) | noise band (over median) |
| rs/llvm | enforce_limits L | 0.915 (0.908-0.927) | at or under hand |
| rs/llvm | row_buttons M | 1.981 (1.977-1.989) | over hand in every run |
| rs/llvm | bytes_text M | 0.676 (0.658-0.707) | at or under hand |
| rs/llvm | read_entry M | 1.044 (0.966-1.076) | noise band (over median) |
