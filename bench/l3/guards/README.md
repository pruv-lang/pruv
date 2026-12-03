# LMAP-A guards: pure guard functions from Lair

The pure decision logic of four Lair pieces, ported from the Lair source at commit **657ef63e**
(`/Users/spica4345/Projects/lair`, read only). Shape comes from hand Rust (`hand/guards.rs`, written first). The Pruv port
(`root.pruv`) has the same structure. Node only judges the output.

| Lair source (657ef63e) | Port | What it decides |
|---|---|---|
| `src/host/guest-page-number.ts` | `guest_page_number_of` | a guest page number is an integer in 1..=2,147,483,647, otherwise none |
| `src/speech/index.ts:29,72` | `audio_ctx` | whisper `audioCtx` is 750 (15 s window) on a fast-window build for PCM of at most 14 s of 16 kHz 16-bit audio, otherwise 0 |
| `src/dialog/message-box.ts:37-41,73,79-94,105-106` | `Dialog::{start, initial_focus, answer, key}` | one answer per dialog; Escape gives cancelId; Tab cycles focus; Enter/Space outside the buttons gives defaultId |
| `src/documents/kinds.ts` | `extension_of`, `kind_of` | the document kind from the extension of the last path component |

Boundary decoding (not ported, done by the caller or the harness):
- the `unknown` page value becomes `Option<i64>`: `Some(n)` for a number that is an exact integer in i64 range;
- the DOM `event.key` string becomes `Key`;
- `document.activeElement` becomes the button index `at` (-1 outside the buttons).

## Run

```
python3 bench/l3/guards/run.py --only cases     # generated cases, Node judge, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/guards/run.py --only mutants   # 13 string mutants of root.pruv (rs/rust)
python3 bench/l3/guards/run.py --only perf --rounds 21 --sizes 10000,1000000   # M/L cell vs hand
```

`cases` needs Node 26 (it imports the .ts files directly), and the Lair checkout to read 657ef63e with `git show`. The
judge transcribes the speech rule and the message-box rule with line citations. Outputs go to `work/` (ignored).

## Structure table (hand Rust vs Pruv Rust output): 0 differences

| Function | Types / ownership | Loops | Allocation / copies |
|---|---|---|---|
| `guest_page_number_of` | `Option<i64>` in and out, guarded match | none | none |
| `audio_ctx` | `bool, i64 -> i64`, two consts (224000, 750) | none | none |
| `Dialog::start` | 4-field Copy struct, `Option<Dialog>` | none | none |
| `Dialog::initial_focus` | `self` by value (Copy) | none | none |
| `Dialog::answer` | `&mut self`, latch then `Some(index)` | none | none |
| `Dialog::key` | `&mut self`, `Key` / `KeyAction` enums; the id is read into a local before `self.answer(id)` | none | none |
| `extension_of` | `&str -> &str` borrowed from the name (internal) | two reverse byte scans (`/` `\`, then `.`) | none; one subslice |
| `ext_is` | two `&str`, byte compare with ASCII A-Z folding | one index loop | none |
| `listed` | `[&str; N]` by value (N per table: 8, 46, 15) | one index loop | none (static strings) |
| `kind_of` | three local `[&str; N]` tables, borrowed `ext` | through `listed` | none |
| `dialog_session_test` | slices in, `&mut [i64]` out (harness driver, `_test`) | one event loop | none |

TS allocates a lowered copy of the extension (`toLowerCase`). Both ports compare in place.

## Intent / bug / accident

- Guest page. Intent: an integer in 1..MAX. Every non-number, non-integer or out-of-range value gives `undefined`. The
  JSON-layer `Option<i64>` keeps that exactly (including `-0`, `1.0` and `2^53+` values).
- Speech. Intent: windows of at most 14 s use 750. Accident, kept exactly: TS compares `byteLength / 2` as a real
  number, so an odd 448001 bytes (224000.5 samples) gives 0. The port uses `bytes <= 2 * 224000`.
- Dialog. Intent: one answer, Escape cancels, Tab cycles, Enter/Space outside the buttons gives the default.
  Accidents kept as TS does them:
  - Escape ignores `isComposing`.
  - An out-of-range `cancelId` / `defaultId` is sent as is.
  - After the answer, Escape/Enter still prevent the default (`Held`).
  Dropped: the `nodes.length > 0` Tab check, which cannot fail after `start` refused count 0.
- Kinds. Intent: ASCII extension tables, case-insensitive, last path component, a leading dot is not an extension.
  One accident becomes a known difference (below).

## Known differences (judged by the spec, not by TS)

| Id | TS | Port | Spec judge |
|---|---|---|---|
| KD-1 | `toLowerCase` maps U+212A KELVIN SIGN to `k`: `a.Key` gives `unsupported`, `a.Kt` gives `text` | `unknown` | extensions compare ASCII case-insensitively; a non-ASCII byte matches no table entry (`run.py` `spec_judge`) |

No other Unicode case mapping lands on an ASCII table letter. U+0130 lowers to `i` plus a combining dot, and the cases
include it.

## Results (2026-12-04)

- Cases: 6840 cases (boundaries + 3000-seed random). rs/rust and rs/llvm both have 0 unexplained differences, for hand
  and for Pruv. KD-1 accounts for 2 cases.
- Mutants: 13 of 13 killed.
  - Rejected by `verify`: guest `<` and `>= 0`; audio `<` and `/2`; Tab shift `<`; no answer latch; Enter ignoring
    composing; any default focus.
  - Caught by the judge: the dot-first rule, backslash, the `Z` fold, the svg entry, tsv.
- Perf: PC Linux lane (WSL, 20 cpus, load 6.8), 21 rounds, median ns. The ratio is Pruv / hand. Allocations are equal
  (0, and 1 for the harness `out` vec in dialog).

| Cell | rs/rust M (1e4) | rs/rust L (1e6) | rs/llvm M (1e4) | rs/llvm L (1e6) |
|---|---|---|---|---|
| `kind_of` over names | 0.887 | 0.981 | 1.023 | 1.077 |
| `guest_page_number_of` + `audio_ctx` | 1.003 | 0.998 | 2.327 | 2.239 |
| dialog session (Tab/Enter/other keys) | 0.807 | 0.996 | 1.080 | 0.934 |

  rs/rust is within noise of 1.0. rs/llvm is open (not a pass). Pruv functions there are calls into a separate
  object that the hand loop cannot inline. The two-instruction guards pay about 1.2 ns per call (2.2-2.3x), and
  `kind_of` pays 2-8%.
