# LMAP-EC / LMAP-YA: browser display: the display half of `browser-tools.ts` (Lair @ dc75b4738)

Lair's progress log shows what a browser tool was given and what it returned, with secrets hidden. The display half of
`src/backend/browser-tools.ts` (lines 159-271) decides that. It hides secret query values, nested addresses, user info and
fragments in URLs (`urlForDisplay`). It cuts URLs out of result text (`browserResultForDisplay`). It keeps only the
input fields in the tool's schema and shows lengths in place of typed text (`browserInputForDisplay`). Callers (context
only) are the browser tool runner and the activity log.

Re-pinned from 38275d93 to dc75b4738 (LMAP-YA). One behaviour change: under `type` and `dialog`, the `html` key is now
shown as a length, like `text` (line 246).

Hand Rust came first (`hand/browdisp.rs`). Pruv follows with the same 30 fns in the same order (`root.pruv`). The judge
is Node running the Lair lines themselves. The host half stays outside the port: `new URL`, `URLSearchParams`, the JSON
walk, the tool spec lookup (no spec: the port is not called) and building the shown strings.

## Pieces (Lair commit dc75b4738, src/backend/browser-tools.ts)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| 159 | `SECRET_NAME = /token\|secret\|...\|sig/i` | `secret_name(name) -> bool`; `ascii_lower`, `lit_at`, `keyword_at` |
| 161 | `SECRET_PAIR = /(?:token\|...)[\w.-]*\s*[=:]/i` | `secret_pair(text) -> bool`; `word_dot_dash`, `space_len`, `skip_space` (the JS `\s` set) |
| 162 | `URL_DEPTH = 3` | `url_depth() -> usize` (a fn: `pub const` is not exported) |
| 165-169, 183, 185 | the frame of `urlForDisplay`: depth, `new URL` throws, user info, fragment | `url_hide(parsed, has_user, has_hash, depth) -> UrlHide` |
| 172-179 | one query pair: secret name, `//` nested, scheme nested, secret pair or `u:p@` value | `query_value(name, raw) -> QueryValue`; `nested_url_kind -> Option<Nested>`, `userinfo_like` |
| 189 | `chars(n)` | `plural(n) -> bool` |
| 194 | `/(?:^\|__\|\.)browser_evaluate$/` | `is_evaluate(name) -> bool` |
| 195-198 | URL spans in result text and their tails | `url_spans(text) -> Vec<Span>` (byte start, end before the tail); `url_char`, `tail_char` |
| 203 | `OMITTED_TEXT` | `omitted_text(lang: Lang) -> String` |
| 206-208 | `browserDetailI18n` | `detail_i18n(ko, en) -> bool` |
| 211-213 | `browserToolShortName` | `short_name(name) -> usize` (byte start after the prefix) |
| 227-229, 242-243, 253 | `.length`, `plain` 300-unit cut, ref <= 200, selector <= 300 | `utf16_units`, `plain_cut -> Option<usize>`, `ref_kept`, `selector_kept` |
| 219-270 | the op x key chain and the dropped count | `field_rule(op, key) -> Rule`, `value_form(rule, vtype) -> Form`, `input_forms(op, keys, vtypes) -> InputForms` |
| 260-266 | run steps: at most 20, tool kept or omitted, args by recursion | `run_step_cap(n)`, `step_tool(is_string, tool, args) -> StepTool` |

Not ported: the rest of `browser-tools.ts` (tool specs, schemas, the runner), and the host half named above.

## Structure (hand = Pruv)

Same 30 fns in the same order, same types: enums `UrlHide`, `Nested`, `QueryValue`, `Lang`, `Op`, `Key`, `VType`,
`Rule`, `Form`, `StepTool`; records `Span`, `InputForms`; `Option` for "no nested address" and "no cut"; `usize`
positions and counts, `u8` bytes. No integer codes or sentinels; case words exist only in `harness.rs` and `judge.mjs`.

Spelling differences forced by the language (no structure difference):

| spot | hand | Pruv | gap row |
|---|---|---|---|
| `input_forms` list params | `&[Key]`, `&[VType]` | `Vec<Key>`, `Vec<VType>` read with `vec_get` (the harness passes `&v` to both) | LMAPPLAN137-G1/G2 |
| scanner params | `&[u8]` | `str` with a `str_bytes` view | LMAPYA-S1 |
| `ascii_lower` body | `to_ascii_lowercase()` | explicit range compare | LMAPXT-G1 |

## Run

```
python3 bench/l3/browdisp/run.py --only cases     # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/browdisp/run.py --only mutants   # root.pruv mutants on rs/rust
python3 bench/l3/browdisp/run.py --only perf      # smoke cells M, L (url_spans) and D (input decision) vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show dc75b4738:src/backend/browser-tools.ts`), or `--lair-copy DIR`
holding that file at that commit. The compiler is `PRUVC_RS` or `pruvc-rs/target/release/pruvc`. Outputs go to
`work/`, which is ignored. Every run also checks the structure: the fn names in `root.pruv` and in hand, in order.

The judge (`judge.mjs`) runs lines 159-271 as written, asserted against the file at dc75b4738 by line number, first line
and sha256 prefix (LMAP-O). It adds a two-line stub prelude for the file's imports that the range uses (`wire` on line
206-207, the default `browserTools('ko')` on line 219; no case reaches them) and one export line. The regex literals the
port matches alone (lines 176, 177, 178, 194, 195, 196) and the query branch (lines 174-178) are read from the copied
lines by number, so they are the Lair text too. The judge rewrites the H, T and G case lines into the words the port
takes (the host half), and checks that its URL span splice gives exactly `browserResultForDisplay`.

Case kinds: N `SECRET_NAME`, P `SECRET_PAIR`, K nested kind, Q one query pair, H `urlForDisplay` frame (6 depths),
E evaluate tool, U URL spans, S short name, C `chars`, O `OMITTED_TEXT`, I `browserDetailI18n`, L `.length`, X the
plain cut, R ref / selector limits, Z the step cap, T one run step, G one `browserInputForDisplay` call (every op x 20
keys x 11 values, `html` beside `text`, then random inputs of several keys including integer-like ones that
`Object.entries` puts first). Boundaries: every JS white-space char and near misses, the 300 / 200 / 100 unit limits
with emoji and Hangul, tails, upper case schemes, stops. Then random cases (seed 1). Fixed cases: U+0000-U+001F, `"`,
`\`, U+2028, U+2029 and U+FEFF in every text input, empty key lists, a run with 0 and 21 steps.

Perf cells (smoke): `url_spans` over generated page text with addresses (M 1 KiB ×20,000, L 1 MiB ×20). D is the input
decision of a 20-step run, 100,000 times: `input_forms` for the run call, `run_step_cap(20)`, then per step
`step_tool` and `input_forms` for a type, fill or navigate step.

## Results (2026-12-10, LMAP-YA)

- Structure: 30 fns, same names in the same order.
- Cases (Mac): 16,268 = 11,854 generated + 4,414 fixed. rs/rust 0 and rs/llvm 0 unexplained differences. 3 expected
  values follow KD-1.
- Mutants (23 string edits of root.pruv, rs/rust, verified build, Mac): 23/23 killed. 7 rejected by the contracts, 16
  detected by the cases.
- Perf smoke (PC Linux, compiler main ea8f3c2b, verified, 3 runs of 11 rounds, PC loaded: 1-min load 18-29, so smoke
  only). Pruv / hand time, runs 1 / 2 / 3. Peak heap is equal in every cell; allocations are equal except rs/llvm D.

| cell | rs/rust | rs/llvm | allocs per round (Pruv / hand) |
|---|---|---|---|
| url_spans M | 0.672 / 0.675 / 0.641 | 0.913 / 1.004 / 0.977 | 80,000 / 80,000 |
| url_spans L | 0.648 / 0.618 / 0.629 | 0.707 / 0.920 / 0.816 | 280 / 280 |
| decision D | 1.008 / 0.835 / 0.929 | 3.054 / 2.700 / 2.693 | rs/rust 2.1M / 2.1M, rs/llvm 8.4M / 2.1M |

## Gaps met

- LMAPYA-P1: rs/llvm D, 2.7-3.1x time and 4x allocations. `input_forms` allocates 4 times per call (hand 1): the
  generated binding copies both `Vec<enum>` params into `i64`-wide element vectors, and copies the `Vec<Form>` result
  from the 8-byte llvm enum into the 1-byte Rust one.
- LMAPYA-P2 / P3: one run each of rs/rust D (1.008) and rs/llvm M (1.004) over 1.0x.
- LMAPYA-S1: no `[u8]` helper params from a `str` view in the shape hand uses; the scanners take `str` and make the view
  inside.
- LMAPPLAN137-G1/G2 (no slice of an enum as a param), LMAPXT-G1 (`ascii_lower` spelled as a range compare).

## TS behaviour rows (intent / bug / accident)

| row | TS behaviour | class | port |
|---|---|---|---|
| B1 | `/i` without `u` folds only ASCII, so `ſig` and `Kıy` are not secret names | intent of the regex as written | same (ASCII fold) |
| B2 | A failed parse shows `주소 N자` with N in UTF-16 units | intent (doc comment: keep only the length) | same (host text, `utf16_units`) |
| B3 | URL tails `.,;:!?)]}` stay outside the hidden span; `http://.` hides an empty-host span | intent (line 196) | same |
| B4 | `plain` cuts at 300 UTF-16 units and can split a surrogate pair, keeping a lone high surrogate | accident of JS strings | KD-1: the port ends before the pair (a UTF-8 `str` cannot hold half a pair); the judge expects the port value on those 3 cases |
| B5 | A run step whose tool is exactly `browser_run` shows no args; `lair_app__browser_run` does | accident (exact-name stop on line 264) | same |
| B6 | An unknown run-step tool shows no args (the recursion returns undefined) | intent (allow list) | same (host lookup) |

KD rows: KD-1 only (B4).
