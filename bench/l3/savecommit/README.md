# LMAP-EW — save dialog commit (Lair `save-commit.ts`)

Lair commit `5ee126a9`. The decision half only; the host keeps every fs call, the random part of the temp name,
`JSON.parse`, the WireError texts and i18n.

| Piece | Lair file:line | Here |
|---|---|---|
| `SAVE_*` codes, `SAVE_SETTLED_CODES` | `src/backend/save-commit.ts:15,25` | i64 code constants, `pub fn settled(code) -> bool` |
| `refusedBeforeWrite` | `src/backend/save-commit.ts:28` | `pub fn refused_before_write(code, is_wire) -> i64` (0 rethrow, 1 refused with the wire text, 2 refused with sourceFailed) |
| `mapped` | `src/backend/save-commit.ts:44` | `pub fn errno_code(errno) -> i64` (busy for EPERM / EACCES / EBUSY, else raw) |
| `sameFile` | `src/backend/save-commit.ts:49` | `pub fn same_file(a_dev, a_ino, b_dev, b_ino)` over decimal text (`decimal_eq`) |
| `DECIMAL`, `EXPECTED_KEYS`, `parseSaveTarget` | `src/backend/save-commit.ts:57,58,61` | `pub fn decimal_ok(text)` (1..40 ASCII digits), `pub fn target_code(...)` (0 create, 10 replace, 2 changed) |
| `matches`, `assertNotSource` | `src/backend/save-commit.ts:77,80` | private `fn matches` (five fields in `EXPECTED_KEYS` order), `pub fn source_code(...)` |
| `checkedFolder` (+ the openPending catch) | `src/backend/save-commit.ts:86,118` | `pub fn folder_code(errno, is_dir, is_link, opening)`, `pub fn plain_code(plain)` |
| `verifyReplace` check order | `src/backend/save-commit.ts:93` | `pub fn replace_code(errno, is_link, is_file, 5 current, 5 expected)`, `pub fn probe_code(opened)` |
| `openPending` decisions | `src/backend/save-commit.ts:115` | `pub fn create_code(errno)`, `errno_code` (temp open), `pub fn temp_stat_code(is_file)` |
| `commitPending` decisions | `src/backend/save-commit.ts:140` | `written_code`, `left_code`, `plain_code`, `folder_code`, `parent_code`, `link_code`, `errno_code` (rename), `saved_code`, `after_code` |
| `abandonPending` decision | `src/backend/save-commit.ts:176` | `pub fn abandon_unlink(errno, is_file, dev, ino, id_dev, id_ino) -> bool` |

Not ported (host): `expectedOf` (five `String(bigint)` texts, no decision), `syncDirectory` and every other fs call,
`randomUUID`, `dirname` / `join`, `JSON.parse`, the `PendingSave` record and file handle, WireError construction and
the i18n texts.

Files: `hand/savecommit.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (host glue
for `saveBytes` over a scripted file system, cases + perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py`
(runner), `pruv.json`.

## Entries

- Save codes: ok 0, conflict 1, target-changed 2, not-file 3, busy 4, unconfirmed 5, same-source 6, verify-failed 7,
  refused 8 (1..8 are `SAVE_SETTLED_CODES`), raw OS error passed through 9.
- Target codes: create 0, replace 10, refused 2. Mode field: 1 `'create'`, 2 `'replace'`, 0 anything else.
- errno: the host maps the portable `code` string: EPERM 1, ENOENT 2, EACCES 13, EBUSY 16, EEXIST 17, ENOTDIR 20,
  -1 any other code, 0 no error.
- bigint stat fields and expected fields are decimal text. `String(bigint)` has no leading zeros, so a text compare is
  the TS compare; an expected `"007"` never matches 7 in either (intent: a forged identity is refused as changed).
- `parseSaveTarget` reads `unknown`: the host passes a nullish flag, the mode code, an expected-is-object flag and per
  key a string flag plus a text (a number field still passes its text, so the string flag decides).

## Intent / bug / accident

No KD rows. Every TS behaviour the cases reach was sorted as intent: leading zeros refused, extra expected keys
ignored, a failed write-open probe is busy whatever the error, a close error in `syncDirectory` wins over the sync
error, every failure after the commit is unconfirmed (the OS text kept, `''` for an inner WireError). `spec.ts` is
`lair.ts` unchanged.

## How to run

```
PRUVC_RS=<pruvc> python3 bench/l3/savecommit/run.py                 # cases, mutants, perf (needs /Users/spica4345/Projects/lair at 5ee126a9)
PRUVC_RS=<pruvc> python3 bench/l3/savecommit/run.py --only cases    # or mutants / perf
python3 bench/l3/savecommit/run.py --random 4000                    # random save worlds (default 20000)
python3 bench/l3/savecommit/run.py --lair-copy DIR                  # DIR/src/backend/save-commit.ts at 5ee126a9
```

The PC Linux lane has no Lair repo: use `work/gate/linuxrun.sh` with `--lair-copy`, or run on the Mac. run.py asserts
lines 14-190 (177 lines) by sha256 at 5ee126a9 and writes `work/lair/lair.ts` and `spec.ts`. The stub header scripts
the file system: every fs call pops the next answer of its queue and is traced, and `harness.rs` replays the same
queues through the entries. It builds rs/rust and rs/llvm and compares hand and Pruv against the judge on
`result|trace`.

## Results (2026-12-05, Mac)

- Cases: 27031 (`S20002 T5020 R1009 A1000`), 0 unexplained differences on rs/rust and rs/llvm; no KD. S outcomes:
  ok 6565, raw 5838, verify-failed 3060, busy 1900, changed 1118, unconfirmed 878, conflict 372, refused 142, not-file 129.
- Mutants: 14/14 killed. 13 by the verifier (11 `ensures`, 1 `invariant_preserved`, 1 `invariant_entry`).
  `target_ctime` gives `verify_unknown`, and its unverified build is caught by 6 cases.
- Structure: the same 21 pub fns in the same order as hand, with the same loops and branch order.
- Perf: smoke, loaded. Every cell is under 1.5x hand (smoke only, counted in REMEAS-n).

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 2.2-2.4 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | decimal_ok n=100000 | 1.091 (1.068-1.103) | over hand in every run |
| rs/rust | target_code n=100000 | 1.075 (1.068-1.095) | over hand in every run |
| rs/rust | replace_code n=1000 | 1.058 (0.966-1.085) | noise band (over median) |
| rs/llvm | decimal_ok n=100000 | 1.053 (1.029-1.058) | over hand in every run |
| rs/llvm | target_code n=100000 | 1.076 (1.056-1.094) | over hand in every run |
| rs/llvm | replace_code n=1000 | 0.899 (0.866-0.946) | at or under hand |
