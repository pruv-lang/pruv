# LMAP-EC: browser display: the display half of `browser-tools.ts` (Lair @ 38275d93)

Lair's progress log shows what a browser tool was given and what it returned, with secrets hidden. The display half of
`src/backend/browser-tools.ts` (lines 153-265) decides that. It hides secret query values, nested addresses, user info and
fragments in URLs (`urlForDisplay`). It cuts URLs out of result text (`browserResultForDisplay`). It keeps only the
input fields in the tool's schema and shows lengths in place of typed text (`browserInputForDisplay`). Callers (context
only) are the browser tool runner and the activity log.

Hand Rust came first (`hand/browdisp.rs`). Pruv follows with the same 29 fns in the same order (`root.pruv`). The judge
is Node running the Lair lines themselves. Text stays UTF-8 `str` / `String`. The host half stays outside the port:
`new URL`, `URLSearchParams`, the JSON walk, the tool schema lookup and building the shown strings. It reaches the port
as codes (NOTES Step 0 has the full redesign list).

## Pieces (Lair commit 38275d93, src/backend/browser-tools.ts)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| 153 | `SECRET_NAME = /token\|secret\|...\|sig/i` | `secret_name(name) -> bool`; `keyword_at`, `lit_at` (ASCII case fold) |
| 155 | `SECRET_PAIR = /(?:token\|...)[\w.-]*\s*[=:]/i` | `secret_pair(text) -> bool`; `word_dot_dash`, `space_len`, `skip_space` (the JS `\s` set) |
| 156 | `URL_DEPTH = 3` | `url_depth() -> i64` (a fn: `pub const` is not exported) |
| 159-163, 177, 179 | the frame of `urlForDisplay`: depth, `new URL` throws, user info, fragment | `url_hide_code(parse, has_user, has_hash, depth) -> i64` (1 `***`, 2 length text, else 4 + 8 user + 16 fragment) |
| 166-173 | one query pair: secret name, `//` nested, scheme nested, secret pair or `u:p@` value | `query_value_code(name, raw) -> i64` (1 hide, 2 nested `//`, 3 nested scheme, 0 keep); `nested_url_kind`, `userinfo_like` |
| 183 | `chars(n)` | `plural(n) -> bool` |
| 188 | `/(?:^\|__\|\.)browser_evaluate$/` | `is_evaluate(name) -> bool` |
| 189-192 | URL spans in result text and their tails | `url_spans(text) -> Vec<i64>` (start, end before the tail; byte offsets); `url_char`, `tail_char` |
| 197 | `OMITTED_TEXT` | `omitted_text(lang) -> String` |
| 200-202 | `browserDetailI18n` | `detail_i18n(ko, en) -> bool` |
| 205-207 | `browserToolShortName` | `short_name(name) -> i64` (byte start after the prefix) |
| 221-223, 236-237, 247 | `.length`, `plain` 300-unit cut, ref <= 200, selector <= 300 | `utf16_units`, `plain_cut` (byte end, -1 whole), `ref_kept`, `selector_kept` |
| 213-264 | the op x key chain and the dropped count | `field_rule(op, key)`, `value_form(rule, vtype)`, `input_forms(op, keys, vtypes) -> Vec<i64>` (forms, then dropped) |
| 254-260 | run steps: at most 20, tool kept or omitted, args by recursion | `run_step_cap(n)`, `step_tool_code(is_string, tool, args_vtype)` |

Codes. Ops: 0 any other, 1 evaluate, 2 drag, 3 type, 4 dialog, 5 fill, 6 open, 7 navigate, 8 run. Keys: -1 not in the
schema, 0 any other, 1 expression, 2 from, 3 to, 4 text, 5 value, 6 values, 7 fields, 8 url, 9 steps. Value types:
0 string, 1 number, 2 boolean, 3 array, 4 object, 5 null. Forms: 0 omitted, 1 script length, 2 drag entry, 3 text
length, 4 count, 5 fields, 6 url, 7 steps, 8 plain text, 9 kept scalar, 10 dropped.

Not ported: the rest of `browser-tools.ts` (tool specs, schemas, the runner), and the host half named above.

## Run

```
python3 bench/l3/browdisp/run.py --only cases     # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/browdisp/run.py --only mutants   # root.pruv mutants on rs/rust
python3 bench/l3/browdisp/run.py --only perf      # smoke cells M, L (url_spans) and D (input decision) vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show 38275d93:src/backend/browser-tools.ts`), or `--lair-copy DIR`
holding that file at that commit. The compiler is `PRUVC_RS` or `pruvc-rs/target/release/pruvc`. Outputs go to
`work/`, which is ignored. Every run also checks the structure: the fn names in `root.pruv` and in hand, in order.

The judge (`judge.mjs`) runs lines 153-265 as written, asserted against the file at 38275d93 by line number, first line
and sha256 prefix (LMAP-O). It adds a two-line stub prelude for the file's imports that the range uses (`wire` on line
201, the default `browserTools('ko')` on line 213; no case reaches them) and one export line. The regex literals the
port matches alone (lines 170, 171, 172, 188, 189, 190) and the query branch (lines 168-172) are read from the copied
lines by number, so they are the Lair text too. The judge rewrites the H, T and G case lines into the codes the port
takes (the host half), and checks that its URL span splice gives exactly `browserResultForDisplay`.

Case kinds: N `SECRET_NAME`, P `SECRET_PAIR`, K nested kind, Q one query pair, H `urlForDisplay` frame (6 depths),
E evaluate tool, U URL spans, S short name, C `chars`, O `OMITTED_TEXT`, I `browserDetailI18n`, L `.length`, X the
plain cut, R ref / selector limits, Z the step cap, T one run step, G one `browserInputForDisplay` call (every op x 19
keys x 11 values, then random inputs of several keys including integer-like ones that `Object.entries` puts first).
Boundaries: every JS white-space char and near misses, the 300 / 200 / 100 unit limits with emoji and Hangul, tails,
upper case schemes, stops. Then random cases (seed 1, 4000 G and 4000 text cases).

Perf cells (smoke): `url_spans` over generated page text with addresses (M 1 KiB ×20,000, L 1 MiB ×20). D is the input
decision of a 20-step run, 100,000 times: `input_forms` for the run call, `run_step_cap(20)`, then per step
`step_tool_code` and `input_forms` for a type, fill or navigate step.

## Results (2026-12-05)

- Structure: 29 fns, same names in the same order.
- Cases (PC Linux lane, `linuxrun.sh` rc 0; also on the Mac): 11,291 (N 612, P 650, K 639, Q 979, H 180, E 506, S 545,
  U 565, C 6, O 2, I 8, L 502, X 32, R 32, Z 6, T 144, G 5,883). rs/rust 0 and rs/llvm 0 unexplained differences.
  3 expected values follow KD-1.
- Mutants (rs/rust, PC Linux lane): 17/17 killed. 11 were detected by the cases and 6 rejected by the contracts (depth,
  hash_bit, userinfo_first, span_next, ref_200, step_cap). A first `step_cap` draft (`>= 20`) was an equivalent mutant
  and was replaced.
- Perf: smoke, loaded (Mac, load average 65-71; smoke only, counted in REMEAS-n). Median ns over 11 rounds, ratio = Pruv /
  hand, allocations equal in every cell. Every ratio is under 1.5.

| back end | cell | Pruv ns | hand ns | ratio |
|---|---|---|---|---|
| rs/rust | url_spans M | 46690667 | 78633708 | 0.59 |
| rs/rust | url_spans L | 77488833 | 108041791 | 0.72 |
| rs/rust | decision D | 369045250 | 354349333 | 1.04 |
| rs/llvm | url_spans M | 107667041 | 111367125 | 0.97 |
| rs/llvm | url_spans L | 141472625 | 156099167 | 0.91 |
| rs/llvm | decision D | 375559709 | 420020875 | 0.89 |

## TS behaviour rows (intent / bug / accident)

| row | TS behaviour | class | port |
|---|---|---|---|
| B1 | `/i` without `u` folds only ASCII, so `ſig` and `Kıy` are not secret names | intent of the regex as written | same (ASCII fold) |
| B2 | A failed parse shows `주소 N자` with N in UTF-16 units | intent (doc comment: keep only the length) | same (host text, `utf16_units`) |
| B3 | URL tails `.,;:!?)]}` stay outside the hidden span; `http://.` hides an empty-host span | intent (line 190) | same |
| B4 | `plain` cuts at 300 UTF-16 units and can split a surrogate pair, keeping a lone high surrogate | accident of JS strings | KD-1: the port ends before the pair (a UTF-8 `str` cannot hold half a pair); the judge expects the port value on those 3 cases |
| B5 | A run step whose tool is exactly `browser_run` shows no args; `lair_app__browser_run` does | accident (exact-name stop on line 258) | same |
| B6 | An unknown run-step tool shows no args (the recursion returns undefined) | intent (allow list) | same (host lookup) |

KD rows: KD-1 only (B4).

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.1-1.3 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | decide cell=D | 0.950 (0.940-0.951) | at or under hand |
| rs/rust | spans cell=L | 0.778 (0.771-0.782) | at or under hand |
| rs/rust | spans cell=M | 0.709 (0.707-0.717) | at or under hand |
| rs/llvm | decide cell=D | 0.864 (0.858-0.867) | at or under hand |
| rs/llvm | spans cell=L | 0.948 (0.932-0.972) | at or under hand |
| rs/llvm | spans cell=M | 0.890 (0.881-0.897) | at or under hand |
