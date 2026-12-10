# grokhome (LMAP-BM / LMAP-ZW): the pure pieces of Lair's grok home

Lair commit **dc75b4738** (`grok-home.ts` is byte-identical to the first port's a82308fe), `src/backend/grok-home.ts`. Ported:

| Lair (line) | port | note |
|---|---|---|
| `ASK_TOOLS` (52), `DENY_TOOLS` (55) | `ask_tools` / `deny_tools` (+ `ask_tool_at` / `deny_tool_at`) | consts → fns (LMAPAL-G2) |
| `grokAsks` (59) | `grok_asks` (+ `has_pair`) | `ASK_SET.has` → a linear find over the 9 names (LMAPBB-G1), `includes('__')` → a byte-pair scan |
| `CONFIG` (63) | `config` | the text as a `str` fn |
| `hookCommand` (96) | `hook_command(decision: Decision, reason, platform: Platform)` | `'ask' \| 'deny'` → `enum Decision`; `process.platform` → `enum Platform { Darwin, Win32, Other }` |
| `hookFile` (104) | `hook_file(ask, deny, platform: Platform)` (+ `push_exact` / `push_entry`) | `engineText(ENGINE_TEXT.grokHook, 'en').ask/.deny` → params; `JSON.stringify(…, null, 2)` printed by hand |
| `WORKER_SANDBOX` (246) | `worker_sandbox` | |
| `RG_START_FAILURE` (251), `isRipgrepStartFailure` (252) | `rg_start_failure` / `is_ripgrep_start_failure` (+ `rg_phrase_at`, `lower_ascii`, `has_phrase`) | the `/…/i` alternation → 5 phrases, ASCII fold |
| `isGrepTool` (254) | `is_grep_tool(has, name)` | `string \| undefined` → a `(has, text)` pair |
| `grepStartFailure` (268) | `grep_start_failure(code: Option<i64>, err, body, keys, escaped) -> Option<GrepIssue>` (+ `collapse_ws`, `cut_units`, `verdict_of`, `grep_short`) | `GrepIssue { kind: IssueKind, text: String }`, `undefined` → `None` |
| `workerSandboxToml` (319) | `worker_sandbox_toml(vendor)` | |

`redactProviderKeys` and its private fns (`Run`, `redacted` … `redact_provider_keys`, the tail of both files) are
`bench/l3/keyredact/root.pruv` and `bench/l3/keyredact/hand/keyredact.rs` as of LMAP-ZP (local main b8380fd0, Lair
dc75b4738), copied unchanged (the keyredact folder is not touched). Not ported: `grokHomeOf`, `grokHomesFor`, `accountFolder`, `prepareGrok*`, `grokEnvironment` (LG-16:
file system / env), `vendorIssue` (LMAPBB-G2: `new Date()`), `stderrText` / `toolOutputText` (`unknown` walks; the
inputs `err` / `body` come in as already decoded texts).

| file | what |
|---|---|
| `hand/grokhome.rs` | hand Rust, written first |
| `root.pruv` | the port: the same 39 fns and 5 types in the same order (`run.py` compares every signature) |
| `judge.mjs` | Node runs the exact Lair lines (`lair.ts`) and the spec (`spec.ts` = lair.ts + the KD-1 / KD-S edits) |
| `harness.rs` | runs hand and Pruv per case line; `perf` lanes (hand / Pruv timed in alternation, allocs and peak heap) |
| `run.py` | the Lair lines (9 grok-home ranges + 5 provider-accounts ranges, asserted by line number and sha256), cases, compare, mutants, structure, perf |

Run: `python3 bench/l3/grokhome/run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N]
[--cells M,L] [--mutants a:b] [--no-verify] [--lair-copy DIR]`. The pinned files are read from the repo in `LAIR_REPO`
(default `~/Projects/lair`) at dc75b4738, or from `--lair-copy DIR` (a folder holding `src/backend/grok-home.ts` and
`src/backend/provider-accounts.ts` at that commit). Linux lane: `bash work/gate/linuxrun.sh -C <worktree> --
'python3 bench/l3/grokhome/run.py --only perf --rounds 15'` (exit 90-93 = lane down, run it on the Mac).

## Shape

- Static str fns are bound with `let` before use, `subview` only as a direct call argument.
- Language-forced: `is_grep_tool(has, name)` stays a pair (an `Option<str>` param is refused, LMAPUZ-G1); constants and
  `str` tables are fns (LMAPAL-G2, LMAPPLAN136-G1 / G2).
- Pruv-only run-time guards: the char-boundary check before the trimmed `subview`s in `grep_start_failure` (never taken:
  trim bounds are boundaries) and `len(command) <= MAX_TEXT` in `push_entry`.
- `grepStartFailure`'s input: `code` (`Some` when exit_code is a number), `err` (= `stderrText(raw.stderr)`), `body`
  (= `toolOutputText(content, rest)`), and the keyredact `keys` / `escaped` lists. The judge builds
  `{ content: body, rawOutput: { stderr: err, exit_code? } }`, so `err` / `body` reach the Lair lines unchanged
  (stderr under 2000 units and a string body pass `stderrText` / `toolOutputText` as they are).
- Codes: the judge passes `exit_code` as a JS number. The port's `code` is `Option<i64>`; JS values that are not integers map
  (in `run.py code_i64`) to the i64 that gives the same verdict: an integer stays itself, NaN → 2, a non-integer x < 0
  → -1 else 2, -Infinity → -1, Infinity → 2 (only `=== 0`, `=== 1` and `< 0` are asked).
- No clock, no env, no fs; the platform is a param. LMAPAR-G2: the verdict text is the Lair text
  (no reformatting); the judge compares bytes.

## Semantics

- **JSON escapes** (`JSON.stringify` of `decision`, `reason` and of the hook command): `"` → `\"`, `\` → `\\`, `\b`
  `\f` `\n` `\r` `\t` as letters, the other C0 chars `\u00xx` (lower hex), everything else as is, U+2028 / U+2029
  included (`JSON.stringify` leaves them). `JSON.stringify` also writes a lone surrogate as `\udXXX`; a Pruv / Rust
  `str` is UTF-8 and cannot hold one, so that branch is unreachable, not a difference (judge tag `LS`: 0).
- **TOML escapes** (`workerSandboxToml`'s `replace`), every char judged:

  | char | written |
  |---|---|
  | `"` (0x22) | `\"` |
  | `\` (0x5c) | `\\` |
  | 0x0a | `\n` |
  | 0x09 | `\t` |
  | 0x0d | `\r` |
  | 0x00-0x08, 0x0b, 0x0c, 0x0e-0x1f, 0x7f | `\u00xx`, lower hex, 4 digits |
  | everything else (0x20-0x7e but `"` `\`, all non-ASCII) | as is |

  Every C0 char, 0x7f, `"` and `\` is a case (`T`), alone and inside paths. 0x80-0x9f (C1) are outside the class and
  stay as is in both. Non-ASCII is never in the class, so byte-wise escaping over UTF-8 equals the UTF-16 `replace`.
- **KD-1 (accident, Unicode white space)**: `isGrepTool`'s `.trim()`, the `err` / `body` `.trim()` and
  `.replace(/\s+/g, ' ')` in `grepStartFailure` take Unicode white space (U+00A0, U+1680, U+2000-U+200A, U+2028,
  U+2029, U+202F, U+205F, U+3000, U+FEFF). The port takes ASCII 9..13 and 32. spec.ts swaps in ASCII
  (`replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '')`, `[\t\n\v\f\r ]+`).
- **KD-2 (no difference, lower)**: `isGrepTool`'s `.toLowerCase() === 'grep'` → ASCII fold then compare. A non-ASCII
  char can only change the answer if its lowercase holds `g`, `r`, `e` or `p`. Brute force over every code point
  ≥ 0x80 (Node 26.4.0): no non-ASCII lowercase holds any of them; the only non-ASCII chars whose lowercase holds ASCII
  at all are U+0130 (→ `i̇`) and U+212A KELVIN SIGN (→ `k`). So `toLowerCase() === 'grep'` iff the text is 4 ASCII
  bytes that fold to `grep`, which is what the port checks. Cases cover `GREP`, `Grep`, look-alikes (`GRİP` with U+0130,
  Cyrillic `е`, `ǵ`), and near misses (`greq`, `GREZ`, `gres`).
- **The `/i` regex without `u`**: `RG_START_FAILURE` has `i` but not `u`, so matching uses the non-Unicode
  Canonicalize (`toUpperCase` per UTF-16 unit, kept only if the result is one unit, and a non-ASCII char never maps
  to ASCII). The phrases are ASCII, so only ASCII case folds matter: U+017F (ſ) and U+212A (K) do **not** match `s` /
  `k` (they would under `/iu`). Checked: 0 non-ASCII BMP chars match any phrase letter. The port lowers ASCII A-Z and
  compares bytes.
- **KD-S (accident, UTF-16 cut)**: `.slice(0, 300)` counts UTF-16 units. The port counts the same units over UTF-8
  (1-3 byte chars one unit, 4-byte chars two) and cuts at the last whole char. When unit 300 falls inside a surrogate
  pair, TS keeps the high surrogate alone (an ill-formed string); the port drops the whole char. spec.ts =
  `.slice(0, 300).replace(/[\uD800-\uDBFF]$/, '')`. Judge tag `KDS` (the TS text is not well-formed and differs).

## Known differences (judged by spec)

| row | kind | TS | port | judge |
|---|---|---|---|---|
| KD-1 | accident (Unicode trim / `\s`) | Unicode white space trimmed and collapsed | ASCII 9..13 and 32 | spec.ts ASCII edits. I 167, V 658 cases |
| KD-2 | none (lower) | `toLowerCase()` | ASCII fold | no difference by the brute force above; no case differs |
| KD-S | accident (surrogate cut) | `slice(0, 300)` may end in a lone high surrogate | whole char dropped | spec.ts drops a trailing high surrogate. V 196 cases |

## Results (LMAP-ZW: Lair dc75b4738, Rust shape)

- Source: 226 lines in 14 ranges of `grok-home.ts` and `provider-accounts.ts` match dc75b4738 (line number and hash).
- Cases (Mac): 6741 in all: the first port's 5515 (same generator and seed) and 1226 fixed cases.

  | C | K | H | J | P | I | V | T |
  |---|---|---|---|---|---|---|---|
  | 1 | 685 | 1090 | 96 | 670 | 695 | 2817 | 687 |

- rs/rust: **0 unexplained differences**. rs/llvm: **0 unexplained differences**.
- KD judged by spec: 1066 (KD-1: I 176, V 694; KD-S: V 196).
- Mutants (rs/rust, PC Linux): 29 of 29 killed; 8 rejected by the prover (deny_name, config_text, fold_range,
  phrase_text, code_ok, code_neg, nocode_err: ensures; deny_n: invariant_entry), 21 detected by cases.
- Structure: 44 items (39 fns, 5 types) in root.pruv and in hand, same signatures in the same order. Diff 0.

### Perf smoke (PC Linux, 15 rounds, median, 1-min load 0.7-0.8; ratio = Pruv / hand)

| cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| asks | 0.889 | 1.102 | 0.953 | 1.066 |
| verdict (`grep_start_failure`) | 0.678 | 0.790 | 0.701 | 0.850 |
| hook (`hook_file`) | 0.936 | 0.908 | 0.965 | 0.930 |
| toml (`worker_sandbox_toml`) | 1.057 | 0.980 | 1.019 | 0.952 |

Allocations and peak heap are equal (Pruv / hand) in every cell except rs/llvm `verdict` L: allocs 164 / 162, peak
3190221 / 2184934 B (1.46x). Cells over 1.0x: LMAPZW-P1..P5. The `verdict` cell is now one call (it was a kind call
plus a text call), so it does not compare one to one with the history below.

## Results (2026-12-04, history: Lair a82308fe, i64 shape, pruvc at f41fcdd9)

- Source: the 9 grok-home ranges and 5 provider-accounts ranges match a82308fe. Structure: 40 fns in root.pruv, 40 in
  hand, same names, same order. All fns verify on both back ends.
- Cases: 5515 (C 1, K 536, H 940, J 20, P 558, I 545, V 2340, T 575): every ask / deny name and near misses, `__` at
  each place, both platforms codes 0-3 and negatives, every C0 byte, `"` `\` U+2028 / U+2029 / 4-byte chars in hook
  texts and vendor paths, the 5 phrases in each case mix and cut by one char, exit codes 0 / 1 / 2 / -1 / none /
  NaN-like, err-or-body choice, ASCII and Unicode white space runs, texts at 299-301 units with 1-4 byte chars across
  the cut, keys inside the verdict text, plus random cases.
  **rs/rust: 0 unexplained differences, rs/llvm: 0 unexplained differences** (KD by spec 1021: KD1 825, KDS 196; LS 0).
- Mutants (27 edits of root.pruv): all killed. Rejected by the verifier 8 (deny_name, config_text, fold_range,
  phrase_text, code_ok, code_neg, nocode_err: ensures; deny_n: invariant_entry); detected by cases 19 (ask_name,
  asks_count, pair_byte, win32_code, printf_text, exact_sep, ask_pair, timeout, phrases_count, grep_len, grep_p,
  collapse_one, cut_astral, cut_300, nocode_body, err_first, toml_del, toml_tab, toml_cr).

## Perf (history: Lair a82308fe, i64 shape)

PC Linux lane (x86_64), 11 rounds, hand / Pruv alternated, median, ratio = Pruv / hand.

| cell | M | L |
|---|---|---|
| grokAsks loop | 1 name | 10,000 names |
| grep_verdict (kind + text) | 200 B stderr | 1 MB stderr |
| hookFile, workerSandboxToml | 1 call | 1,000 calls |

One `grok_asks` call is under the timer's resolution, so the M asks cell runs the 1-name loop 1,000 times per round.
The verdict lanes use exit code 2, 8 keys, and a stderr that ends in `Failed To Launch rg`.

| back end | cell | M | L | allocs M / L (Pruv / hand) | gate |
|---|---|---|---|---|---|
| rs/rust | asks | 0.887 | **1.085** | 0 / 0 | off (LMAPAY-P1) |
| rs/rust | verdict | 0.852 | 0.876 | 10/7, 180/177 | on, ok |
| rs/rust | hook | **1.446** | **1.448** | 25/14, 24334/13334 | off (LMAPAY-P1) |
| rs/rust | toml | **1.125** | 1.005 | 2/1, 2000/1000 | off (LMAPAY-P1) |
| rs/llvm | asks | 0.935 | 1.000 | 0 / 0 | on, ok |
| rs/llvm | verdict | 0.830 | 0.807 | 7/7, 179/177 | on, ok |
| rs/llvm | hook | 1.009 | 0.994 | 14/14, 13334/13334 | on, ok |
| rs/llvm | toml | **1.085** | 1.011 | 1/1, 1000/1000 | off (LMAPAY-P1) |

- **rs/rust hook (1.45)**: the generated Rust makes extra `String`s the hand code does not: `decision` is a
  `String::from("ask"/"deny")` per entry, `hook_command`'s result and `json_escaped`'s result go through
  `string_to_str` copies, and `json_escaped` of the command is a fresh `String` before the push. 11 extra allocs per
  call. rs/llvm emits the same fns with the hand alloc count and is at 1.0. A rust-backend `String` shape cost, the
  VEC-PUSH-1 family (moved-in / moved-out owned values); not worked around.
- **rs/rust toml M (1.125) and asks L (1.085)**: toml makes one extra `String` per call (the generated `worker_sandbox()`
  returns an owned `String`; hand returns `&'static str`); L is 1.005, so the M cell is one alloc on a ~110 ns call. asks L has 0 allocs on both and the same
  loop; not chased (rs/llvm 1.000).
- **rs/llvm toml M (1.085)**: a ~110 ns cell with the same alloc count; L is 1.011. Kept off the gate as the rule says.
- LGLLVM6-V1: the only long `Vec<String>` params are the verdict `keys` / `escaped`, and the verdict cells are under
  1.0 on rs/llvm (0.83 / 0.81), so nothing to record there.

## Perf (PC Linux, REMEAS-2, K=5; history: Lair a82308fe, i64 shape)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | asks cell=L | 1.083 (1.033-1.092) | over hand in every run |
| rs/rust | hook cell=L | 0.910 (0.810-1.069) | noise band (under median) |
| rs/rust | toml cell=L | 0.900 (0.863-1.002) | noise band (under median) |
| rs/rust | verdict cell=L | 0.706 (0.690-0.737) | at or under hand |
| rs/rust | asks cell=M | 0.760 (0.625-0.875) | at or under hand |
| rs/rust | hook cell=M | 0.964 (0.869-1.044) | noise band (under median) |
| rs/rust | toml cell=M | 0.951 (0.887-1.049) | noise band (under median) |
| rs/rust | verdict cell=M | 0.600 (0.529-0.630) | at or under hand |
| rs/llvm | asks cell=L | 1.110 (1.078-1.160) | over hand in every run |
| rs/llvm | hook cell=L | 1.070 (0.931-1.086) | noise band (over median) |
| rs/llvm | toml cell=L | 0.943 (0.885-1.139) | noise band (under median) |
| rs/llvm | verdict cell=L | 0.842 (0.812-0.866) | at or under hand |
| rs/llvm | asks cell=M | 0.942 (0.710-0.942) | at or under hand |
| rs/llvm | hook cell=M | 1.036 (1.013-1.083) | over hand in every run |
| rs/llvm | toml cell=M | 0.923 (0.923-1.010) | noise band (under median) |
| rs/llvm | verdict cell=M | 0.527 (0.511-0.550) | at or under hand |
