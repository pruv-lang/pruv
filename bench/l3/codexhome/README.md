# codexhome (LMAP-UL): Codex account home rules

Port of the pure half of Lair `src/backend/codex-home.ts` at commit `e462eb0f9`: the account env filter, the auth.json
path / shape / freshness rules, the account folder check, the cleanup result wire text, and the blocked-cleanup text
pieces (`failed_reason`, blocked messages / hints / kind / parts, `note_failure`).
Not ported (host): the file system reads (`lstat`, reading auth.json, JSON parsing), the process kill and tree walk,
the i18n lookup (the host passes the ko / en strings), and every `node:path` call beyond the POSIX concat.

- `hand/codexhome.rs`: hand Rust, written first (`u8` / `usize` byte walks).
- `root.pruv`: the Pruv port, same fns in the same order (41 fns, 15 pub), verified on rs/rust and rs/llvm.
- Entries: `account_env`, `auth_path`, `folder_problem -> Option<FolderErr>`, `is_jwt_three_parts`, `auth_damaged`,
  `auth_fresh`, `close_success`, `cleanup_result_wire`, `failed_reason`, `cleanup_failed`, `blocked_messages`,
  `blocked_hints`, `blocked_kind`, `blocked_parts`, `note_failure`.
- The blocked text is four entries (`blocked_messages / hints / kind / parts`) plus `Failure{hint: Option<HintKind>, pid}`
  because `Vec<Hint>` in records and enum payloads in String records are not merged (GAPFIX-12, GAPFIX11-D3/D4).
- Known differences (spec judge = the same Lair lines with the change):
  - KD-1: `toLowerCase()` of env keys is Unicode in TS, an ASCII fold in the ports.
  - KD-2: `slice(0, 500)` may keep a lone surrogate; the port drops a split pair and counts UTF-16 units
    (a 4-byte UTF-8 char is 2 units).
  - KD-3: node `join` normalises a non-normal dataDir; the ports concat with one `/`. POSIX only.
- The port has no UTF-8 validity facts (LMAPHA-G1), so some guards in `failed_reason` are dead on valid input.

## Run

```
PRUVC_RS=<release pruvc> python3 bench/l3/codexhome/run.py                # structure, cases, mutants, perf
python3 bench/l3/codexhome/run.py --only cases|mutants|structure|perf
python3 bench/l3/codexhome/run.py --only cases --lair-copy <dir>         # dir holds src/backend/codex-home.ts at e462eb0f9
```

`judge.mjs` cuts the exact Lair lines (24 pieces, run.py checks each is a run of lines of the copy), runs them as they
are and as the spec variant, and prints spec answer, Lair answer and harness line per case. Ports are judged against
spec; a case where Lair and spec differ is counted under KD-1/2/3.

## Result (PC Linux WSL, 5000 random)

- cases: 8565 on rs/rust and rs/llvm, 0 unexplained differences (KD-1 70, KD-2 88, KD-3 81).
- mutants: 31/31 killed. Structure: 41 fns, 15 pub, diff vs hand = 0.

## Perf smoke (PC Linux WSL, 9 alternating rounds, medians; ratio = Pruv / hand)

| cell | calls | rs/rust | rs/llvm | allocs Pruv/hand (rust) |
|---|---|---|---|---|
| env_M (60 vars) | 20000 | 0.989 | 1.040 | 2140000/2140000 |
| wire_M (2000 chars) | 20000 | 1.030 | 2.497 | 60000/60000 |
| wire_tiny | 200000 | 0.812 | 0.911 | 600000/600000 |
| failed_tiny | 20000 | 1.137 | 1.068 | 160000/40000 (llvm 40000/40000) |
| blocked_M (2000 rows) | 2000 | 1.120 | 1.039 | 108000/108000 |
| blocked_L (20000 rows) | 2000 | 1.223 | 1.066 | 840000/840000 |
| folder_tiny | 200000 | 1.240 | 1.317 | 0/0 |
| jwt_M (1200 chars) | 200000 | 1.032 | 1.020 | 0/0 |
| damaged_tiny | 200000 | 1.002 | 1.350 | 200000/200000 |

Peak heap is equal in every cell except rs/rust failed_tiny (4342 vs 1548 bytes). Smoke only; every cell above 1.0x
has a GAPS row (LMAPUL-P1).
