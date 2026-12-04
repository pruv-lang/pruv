# acctname (LMAP-CW): account id and name rules

Port of the pure half of Lair `src/backend/accounts.ts` at commit `a5814a70`:
`MAX_ACCOUNTS`, `ID` + `validAccountId`, `accountName`, `checkAccountName`, `accountHome`.
Not ported (host): `newAccountId`, `readEngineLogins`, `ensureAccountHome` and the rest of the fs half.

- `hand/acctname.rs`: hand Rust, written first.
- `root.pruv`: the Pruv port, same fns in the same order (12 fns, 5 pub), verified on rs/rust and rs/llvm.
- Entries: `max_accounts() -> i64`, `valid_account_id(str) -> bool`, `account_name(str) -> Option<String>`,
  `check_account_name(engine, raw, acc_engine: [i64], acc_id: Vec<String>, acc_name: Vec<String>, login_name:
  Option<String>, except_account: Option<String>, except_login: bool) -> Result<String, i64>` (Err 1 name shape,
  2 duplicate), `account_home(data_dir, engine, id) -> Result<String, i64>` (Err 1 bad id).
- Engine codes follow the `EngineId` type order (core-types.ts:7,12): 0 codex, 1 claude, 2 grok, 3 agy, 4 opencode,
  5 kiro, 6 qwen, 7 gemini, 8 copilot, 9 cursor. `ENGINE_IDS` (contracts.ts:472) puts agy before grok; the host maps.
- `trim()` is the exact JS white space + line terminator set (byte-pattern table), not a known difference.
- Known differences (spec judge = the same Lair lines with the change):
  - KD-2: `toLowerCase()` is Unicode in TS, an ASCII fold in the ports (judge: ASCII-only lower).
  - KD-3: node `join` normalises a non-normal dataDir (`//`, `.`, `..`, several trailing `/`); the ports concat with
    one `/` unless dataDir is empty or ends in `/` (judge: the port's concat). POSIX only; the Windows separator is
    not ported.

## Run

```
PRUVC_RS=<release pruvc> python3 bench/l3/acctname/run.py                 # structure, cases, mutants, perf
python3 bench/l3/acctname/run.py --only cases|mutants|structure|perf
python3 bench/l3/acctname/run.py --only cases --lair-copy <dir>          # dir holds src/backend/accounts.ts at a5814a70
```

`judge.mjs` cuts the exact Lair lines (run.py checks each cut is a run of lines of the copy), runs them as they are and
as the spec variant, and prints the spec answer, the Lair answer and the harness line per case. Ports are judged
against spec; a case where Lair and spec differ is counted under KD-2 / KD-3. Perf is a smoke only (M = 10,000 calls,
L = 1,000,000 calls, 8 accounts).
