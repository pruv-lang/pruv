# Schedule save check and card lines benchmark (LMAP-VD)

The Pruv and hand Rust ports implement the pure decisions of Lair `src/backend/schedules.ts` at `afb593333`:
`check_input` (checkScheduleInput: the first failing rule in Lair order), `check_save` (checkScheduleSaveInput plus the
edit fallbacks scheduleSaveProblem reads), `save_details` (scheduleSaveDetails card lines), `link_details`
(scheduleLinkDetails), `describe_chat` / `describe_script_chat`, `task_lines` (taskImportDetails, one task per call) and the
scalar helpers they call (`clean_name`, `input_kind`, `isolation`, `clear_precheck`, `check_model`, `check_notify`,
`check_engine_account`, `check_engine_chat`, `check_chat`).
The host does NFC of the name, `URL.parse` of the script url, the i18n / wire texts (each card line is a `Key` and up to two
text args), and runs the already-ported callees whose inputs it reads (checkRepeat, checkLocalInput, checkPrecheck,
checkScheduleStop, checkScriptTrigger: their verdicts come in as `*_bad` flags), and on an edit fills the omitted fields from
the stored schedule first (fillEditOmitted). The judge stubs that fill as the identity, so the edit rows do not test it:
both lanes check the raw value as sent. `space_width` .. `units_over` are copied
unchanged from `bench/l3/schedtext` (LMAP-UV); `clip_value` is copied from there with one added `ensures` (the length bound).

Entry shapes: `&Raw` / `&Input` / `&Card` / `&Task` records with fieldless enums (`Has`, `Kind`, `Tier`, `Iso`, `ChatKind`,
`ClearIn`, `NotifyIn`), `Option<Bad>` verdicts, `Vec<Line>` (`Line { key: Key, a: String, b: String }`) results.
`Option<String>` params stand in for `Option<&str>` (K07). `task_lines` takes one task and the out list (hand appends through
`&mut Vec<String>`, Pruv takes and returns the Vec) because a run-time `requires` cannot yet bound a String field of every
`Vec<Task>` element (GAPS LMAPVD-G1).

Known differences (tagged rows, compared against the spec lane, not Lair):

- KD-16: clipValue's `slice(0, max)` and the 8-unit id heads cut at a UTF-16 unit, so an astral char that straddles the cut
  leaves a lone high surrogate in Lair; the port drops that char whole.

Judge rows are `spec<TAB>lair<TAB>packet`; the judge tags a row exactly when spec and Lair differ. Fixed boundary rows come
before the random rows. The Lair functions are run from exact line cuts (asserted by line) with host stubs.
Run from this directory with Node 22.13+:

```sh
node judge.mjs
python3 run.py --only structure
python3 run.py --only cases --seed 1 --random 3000
python3 run.py --only mutants
python3 run.py --only perf --rounds 9 [--cells check_input_M,save_details_M]
```

Set `LAIR_REPO` for the pinned Git source or pass `--lair-copy DIR` (a directory containing the pinned
`src/backend/schedules.ts`, `src/shared/{schedules,contracts,role-policy,input-limits}.ts`); set `PRUVC_RS` to the pruvc binary.
Build output goes under `work/`. Perf is smoke only.

- Cases: 4088 (seed 1) and 21088 (seed 7); rs/rust and rs/llvm: 0 unexplained differences
- Known differences: KD-16 325 (seed 1), 2092 (seed 7)
- Mutants killed: 62/62 (all by cases)
- Structure diff vs hand: 0 (16 public signatures)
- Smoke: PC Linux, K=9: max 48.56x (rs/llvm import_lines_M; rs/rust 10.19x): the per-task entry (GAPS LMAPVD-G1) makes the
  entry glue walk the whole `out` list on every call (LMAPVD-P1). rs/rust save_details_M 1.485x (requires clones, LMAPVD-P2);
  other cells 0.84-1.16x; rs/llvm peak heap up to 6.11x on save_details_M (LMAPVD-M1)
