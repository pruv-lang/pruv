# LMAP-BO: login terminal text (Lair @ 62c32494)

The text side of the two login flows: what `src/backend/agy-login.ts` reads off the hidden PTY (terminal query
replies, held partial escapes, `clean`, the login method screen, the Google URL in text and in OSC 8 links, the
pasted code check) and what `src/backend/claude-login.ts` reads off `claude auth login` (the login page shape, the
account folder guard, `lastLines`, the wrong code test, the `visit:` URL). Hand Rust first (`hand/logintext.rs`),
Pruv in the same structure (`root.pruv`), contracts pin the boundaries. Node runs the Lair lines as the judge.

## Pieces (Lair commit 62c32494)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `BOUNDARY`, `HOLD_MAX`, `CODE_MAX`, `QUERY_OVERLAP` | agy 29-32, 80 | `boundary`, `hold_max`, `code_max`, `query_overlap` (constants as fns, LMAPAL-G2) |
| `QUERY` + `replyTo` + the onData reply loop | agy 79-87, 272-277 | `query_at`, `push_reply`, `query_replies(scan, skip)` (replies for matches ending after the first `skip` UTF-16 units), `query_tail(scan)` |
| `PARTIAL` + the hold in onData | agy 90, 268-269 | `partial_from`, `partial_tail(raw)` (the UTF-16 index where the held tail starts, or -1) |
| `ANSI`, `CONTROL`, `clean` | agy 91-99 | `ansi_at`, `strip_ansi`, `fix_controls`, `clean` |
| `METHOD_SCREEN` | agy 101 | `method_at`, `method_screen` |
| `URL_AT` + the scanUrl loop | agy 102, 258-261 | `url_char`, `url_next`, entries `url_at_has` / `url_at_text` / `url_at_end` (one match per call from a byte cursor; LMAPAH-G1) |
| `LINK_TARGET` + the onData link loop | agy 104, 279-281 | `link_next`, entries `link_target_has` / `link_target_text` / `link_target_end` |
| `CODE` + the submit check | agy 105, 317 | `code_ok(code)` (after the host's `raw.trim()`) |
| `CLAUDE_LOGIN_PAGE` | claude 16 | `path_char`, `query_char`, `claude_login_page` |
| `guard` | claude 58-64 | `guard_ok(config_dir, home, id, base, parent_base, grand_base)` |
| `lastLines` | claude 67-71 | `https_end`, `notice_end`, `cut_at`, `mark_urls`, `drop_notices`, `join_last`, `last_lines` |
| `WRONG_CODE` | claude 74 | `wrong_code` |
| the `visit:` URL in onData | claude 193 | `login_next`, entries `login_url_has` / `login_url_text` |

Shared helpers: `units` (UTF-16 length), `is_ws` (KD-1), `push_span`, `fold_at` / `same_at` (ASCII case-folded and
exact compare at a byte, literals compared directly, STR-LIT-1 / LMAPBJ-A1).

Host side (not ported): the PTY, timers, `verify()`, the `text` buffer and its `TEXT_LIMIT` / region slicing, the
case-sensitive `region.includes('Select login method')` prefilter (the port is the regex), `isAgyLoginPage`
(src/logic, applied by the host to each URL the entries return), `raw.trim()` in submit (KD-1 applies to it in the
judge), `basename` / `dirname` of the account home (`node:path`, crosses as `base` / `parent_base` / `grand_base`),
`CLAUDE_CONFIG_DIR` absent (the host passes `""`), `output.slice(-MAX_OUTPUT)`.

Params are `str` / `bool` / `i64`, results `bool` / `i64` / `String`. No `Option<String>` param (LMAPAS-G1), no
`Vec` of String-field records (LMAPAM-P1), no `HashSet` (LMAPBB-G1), builders are `s = string_push_str(move s, t)`
(VEC-PUSH-1). Texts are UTF-8 and scanned by byte; UTF-16 counts are only where the host reads them.

Contracts: `is_ws` and the constants are exact; the rest are bounds (result inside the text, `!settled` never
returns a match that ends at the end, short texts give `false`, lengths). They reject 9 of the 22 mutants on their
own; behaviour is pinned by the judge cases and the other 13 mutants.

## Run

```
python3 bench/l3/logintext/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/logintext/run.py --only mutants            # root.pruv mutants on rs/rust
python3 bench/l3/logintext/run.py --only perf --rounds 15   # M / L vs hand
```

Needs `~/.cargo/bin` on PATH (pruvc-rs), Node 26 and the Lair checkout (`git show 62c32494:...`), or `--lair-copy DIR`
holding the two `src/backend/` files at that commit. The judge copy (`work/lair/`): `agy.ts` = agy-login.ts lines
29-32 and 79-105 as written plus the onData / scanUrl / submit lines copied verbatim into glue fns; `claude.ts` =
claude-login.ts lines 14-16, 58-64, 67-71, 74 plus line 193 verbatim. Line counts and sha256 prefixes of both files
and every verbatim snippet (exactly once) are asserted. `spec1.*` = KD-1, `spec.*` = KD-1 + KD-3 + KD-4. Every run
also checks the structure (fn names of root.pruv and hand in file order).

## TS behaviour rows

| row | kind | what | port |
|---|---|---|---|
| terminal queries (DA1, DA2, CPR, kitty `?u`, OSC 10/11 colour) answered, in order; a query already inside the previous 16-unit tail is not answered again | intent | the CLI blocks until answered | `query_replies`, `skip` |
| an escape cut at the chunk end held for the next chunk, up to 16 KiB units; longer passes through | intent | OSC 8 links run past 700 chars | `partial_tail` |
| cursor moves to a new line (`HfABEFd`) become `\n`, right moves (`C`, `G`) a space, other ANSI dropped, CR LF / CR to LF, C0 controls and DEL dropped | intent | keeps screen words apart | `clean` |
| an unterminated OSC is not ANSI: its text stays, the ESC goes with CONTROL | accident | kept | same |
| login method screen: head, 0..300 UTF-16 units, marker `>` `❯` `›`, `1.`, `Google OAuth`, case-insensitive | intent | | `method_screen` |
| URL only after start of text or white space; before settling, a match touching the end is skipped | intent | it may continue in the next chunk | `url_next` |
| CODE: 1..2048 UTF-16 units, no white space, C0, DEL or C1 | intent | | `code_ok` |
| login page: `claude.com` / `claude.ai`, path chars then `oauth/authorize?`, query chars to the end | intent | | `claude_login_page` |
| guard: config dir set and equal to home, folder is `<engine-homes>/claude/<id>` | intent | host login protection | `guard_ok` |
| lastLines: URLs masked, the three login notices dropped (case-insensitive), last 3 non-blank trimmed lines joined by a space, cut at 300 | intent | | `last_lines` |
| `visit:` URL: from the first `visit:` (case-sensitive), else from 0 | intent | | `login_next` |
| KD-1: `\s` / `\S` / `trim()` are the JS white space set (U+00A0, U+FEFF, U+2028, U+3000, ...) | accident | the port uses ASCII 9..13 and 32 (`is_ws`); judged by `spec1.*` (433 KD1 rows: T 165, U 153, M 64, D 25, V 14, K 12) | ASCII |
| KD-3: `lastLines`' `slice(0, 300)` can cut a surrogate pair and leave a lone high surrogate | bug | not valid UTF-8; the pair is dropped whole; judged by `spec.*` (22 KD3 rows) | `cut_at` |
| KD-4: `scan.slice(-16)` can start with a lone low surrogate | accident | no reply changes, but the tail is not UTF-8; the port's tail starts on a code point; judged by `spec.*` (77 KD4 rows) | `query_tail` |
| a text over 1 GiB (`MAX_TEXT`) | out of scope | a 16 KiB / 4 KiB window in Lair; builders stop growing | guard |

## Results (seed 1, 4000 random + boundary cases, Mac)

- Judge: 7630 cases (C 1, Q 1089, P 502, A 746, M 546, U 1163, K 719, D 505, W 374, G 400, T 812, X 388, V 385);
  kd column 7098 `-`, 433 KD1, 22 KD3, 77 KD4, 0 lone surrogates.
- rs/rust: 7630 cases, 0 unexplained differences. rs/llvm: 7630 cases, 0 unexplained differences. Hand: 0 as well.
- Mutants (rs/rust): 22 of 22 killed. Rejected by verify (9): VT not white space, the 16-unit tail +1, hold `>=`,
  the 300 gap +1, settled end +1, DEL in a code, guard parent `codex`, guard empty config dir, `login faile`.
  Detected by cases (13): the CPR
  reply, the DA2 branch, skip `>=`, CSI `d` and `G`, OSC ST, the one-char ESC range, `google oauti`, white space before
  the URL, white space in a link, C1 `0x9f`, the 300 cut, `visit` without the colon (2 cases, added for it).
- Structure: 46 fns in root.pruv and hand, same names in the same order.

## Perf (Mac only, PC remeasure owed; hand and Pruv alternate per round, 15 rounds, median ns, ratio = Pruv / hand)

M: clean + `query_replies` on a 4 KB PTY chunk with escapes (x200), URL list + `method_screen` on a 4 KB screen
(x200), `lastLines` on 2 KB of output (x1000). L: the same on a 1 MB stream with escapes (x1), a 256 KB screen (x1),
16 KB of output (x100).

| backend | cell | ratio run 1 | ratio run 2 (M only) | allocs pruv / hand | gate |
|---|---|---|---|---|---|
| rs/rust | clean M | 1.035 | 1.037 | 2000 / 2000 | on |
| rs/rust | url M | 0.952 | | 45200 / 45200 | on |
| rs/rust | last M | 0.888 | | 3000 / 3000 | on |
| rs/rust | clean L | 0.978 | | 18 / 18 | on |
| rs/rust | url L | 0.875 | | 226 / 226 | on |
| rs/rust | last L | 0.919 | | 300 / 300 | on |
| rs/llvm | clean M | 1.250 | 1.018 | 2000 / 2000 | off (run 1 over 1.05: LGLLVM7-O1 / LMAPAN-P2) |
| rs/llvm | url M | 0.993 | | 45200 / 45200 | on |
| rs/llvm | last M | 1.041 | | 3000 / 3000 | on |
| rs/llvm | clean L | 1.028 | | 18 / 18 | on |
| rs/llvm | url L | 0.888 | | 226 / 226 | on |
| rs/llvm | last L | 0.982 | | 300 / 300 | on |

The rs/llvm clean M rerun at 1.018 points to Mac noise; the cell stays off the gate until the PC lane remeasures.

## Gaps cited

- LMAPAH-G1: the `(has, text)` results are one entry per field (`*_has` / `*_text` / `*_end`).
- LMAPAL-G2: constants as fns.
- LMAPAS-G1: not hit (`CLAUDE_CONFIG_DIR` absent is `""`, which the guard rejects the same way).
- LMAPBB-G1, STR-LIT-1 / LMAPBJ-A1, VEC-PUSH-1: followed (no set, literal compares, `s = string_push_str(move s, t)`).
- LGLLVM7-O1 / LMAPAN-P2: rs/llvm clean M run 1.
- KD-1: Unicode white space, a KD row (not a gap).
