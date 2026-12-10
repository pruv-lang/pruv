# LMAP-A / LMAP-AAC guards: pure guard functions from Lair

The pure decision logic of four Lair pieces, ported from the Lair source at commit **dc75b4738**. Shape comes from
hand Rust (`hand/guards.rs`, written first). The Pruv port (`root.pruv`) has the same structure. Node only judges the
output.

| Lair source (dc75b4738) | Port | What it decides |
|---|---|---|
| `src/host/guest-page-number.ts:1-9` | `guest_page_number_of -> Option<u64>` | a guest page number is an integer in 1..=2,147,483,647, otherwise none |
| `src/speech/index.ts:32-33,94` | `audio_ctx -> u64` | whisper `audioCtx` is 750 (15 s window) on a fast-window build for PCM of at most 14 s of 16 kHz 16-bit audio, otherwise 0 (a value Lair passes on: the model's 30 s window) |
| `src/dialog/message-box.ts:37-41,73,79-94,105-106` | `Dialog::{start, initial_focus, answer, key}`, entries `first_focus` and `dialog_session(count, default_id, cancel_id, events) -> Vec<KeyAction>` | one answer per dialog; Escape gives cancelId; Tab cycles focus; Enter/Space outside the buttons gives defaultId; a click gives its button |
| `src/documents/kinds.ts:1-27` (`extensionOf`, `kindOf`) | `extension_of`, `kind_of` | the document kind from the extension of the last path component |

Boundary decoding (not ported, done by the caller or the harness):
- the `unknown` page value becomes `Option<i64>`: `Some(n)` for a number that is an exact integer in i64 range;
- a DOM keydown or click becomes `Event { input: Input, shift, composing, at: Option<usize> }`; `at` is the focused or
  clicked button, `None` outside the buttons.

Host code of the same files that is not ported: `hasSpeech` (energy check on the audio, `src/speech/index.ts`), the
whisper call itself, and the DOM rendering and sizing of the message box.

## Run

```
python3 bench/l3/guards/run.py --only cases       # generated + fixed cases, Node judge, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/guards/run.py --only mutants     # 17 string mutants of root.pruv (rs/rust)
python3 bench/l3/guards/run.py --only structure   # fns, types, per-fn loops, reservations, pushes
python3 bench/l3/guards/run.py --only perf --rounds 9 --sizes 10000,1000000   # M/L cell vs hand
```

`cases` needs Node 26 and the Lair repo (`$LAIR_REPO`, default `~/Projects/lair`), or `--lair-copy DIR` holding the
four files at dc75b4738. The judged ranges are asserted by line number and sha256. The two small files are imported as
they are; the speech and message-box ranges run inside a stub page in `judge.mjs` (the closing brace of the answer
function, one line past its range, is added there). Outputs go to `work/` (ignored).

## Structure (hand Rust vs root.pruv): 0 differences over 12 fns and 5 types

| Function | Types / ownership | Loops | Allocation |
|---|---|---|---|
| `guest_page_number_of` | `Option<i64> -> Option<u64>`, guarded match | none | none |
| `audio_ctx` | `bool, usize -> u64`, two consts (224000, 750) | none | none |
| `Dialog::start` | 4-field Copy struct, `Option<Dialog>` | none | none |
| `Dialog::initial_focus` | `self` by value, `Option<usize>` | none | none |
| `Dialog::answer` | `&mut self`, latch then `Some(index)` | none | none |
| `Dialog::key` | `&mut self`, `Input` in, `KeyAction` out, `at: Option<usize>` | none | none |
| `first_focus` | scalar in, `Option<usize>` | none | none |
| `dialog_session` | `&[Event]` in, `Vec<KeyAction>` out | one event loop (and the no-buttons fill) | one reservation |
| `extension_of` | `&str -> &str` borrowed from the name | two reverse byte scans (`/` `\`, then `.`) | none |
| `ext_is` | two `&str`, byte compare with ASCII A-Z folding | one index loop | none |
| `listed` | `[&str; N]` by value (8, 46, 15) | one index loop | none |
| `kind_of` | three local `[&str; N]` tables, borrowed `ext` | through `listed` | none |

TS allocates a lowered copy of the extension (`toLowerCase`). Both ports compare in place.

Language-forced shapes:
- `Input` has a `Click` variant next to the keys, with the button in `Event::at`, because a vector of enums with
  payloads is refused as an entry param (LMAPAAC-G1). `Dialog::key` therefore also answers clicks.
- The first focus is its own entry, because a `{ first, actions }` record result is refused on rs/llvm (LMAPAAC-G2).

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
  With no buttons there is no page, so every event is `Pass`. An event naming a button the page does not have cannot
  happen in the DOM; the port and the spec side of the judge give `Pass`.
  Dropped: the `nodes.length > 0` Tab check, which cannot fail after `start` refused count 0.
- Kinds. Intent: ASCII extension tables, case-insensitive, last path component, a leading dot is not an extension.
  One accident becomes a known difference (below).

## Known differences (judged by the spec, not by TS)

| Id | TS | Port | Spec judge |
|---|---|---|---|
| KD-1 | `toLowerCase` maps U+212A KELVIN SIGN to `k`: `a.Key` gives `unsupported`, `a.Kt` gives `text` | `unknown` | extensions compare ASCII case-insensitively; a non-ASCII byte matches no table entry (`run.py` `spec_judge`) |

No other Unicode case mapping lands on an ASCII table letter. U+0130 lowers to `i` plus a combining dot, and the cases
include it.

## Contracts

- `guest_page_number_of`: some exactly for 1..=2147483647, with the same value.
- `audio_ctx`: 750 exactly when the fast window is on and the bytes are at most 448000, otherwise 0.
- `Dialog::key`: every input / focus / answered combination pins the action; the ids never change.
- `first_focus`: some exactly when `0 <= default_id < count`, equal to it.
- `dialog_session`: one action per event. It takes at most 10^6 buttons and 10^6 events.

## Results (2026-12-10)

- Cases: 7189 = 6840 generated (seed 1: guest page 782, speech 776, kinds 3782, dialog 1500) + 349 fixed (each
  U+0000-U+001F in names, empty and dot-only names, page-number edges, dialog ids negative / equal / out of range, empty
  event lists, every input outside and on the last button, Tab ends, clicks after an answer, no buttons). rs/rust and
  rs/llvm both have 0 unexplained differences, for hand and for Pruv. KD-1 accounts for 2 cases.
- Mutants (rs/rust): 17 of 17 killed.
  - Rejected by `verify` (11): guest `<`, `>= 0` and max 2^31; audio `<` and `/2`; Shift-Tab wrap `< 0` and `<= 1`;
    no answer latch; Enter and Space ignoring composing (two mutants); any default focus.
  - Caught by the judge (6): the dot-first rule, backslash, the `Z` fold, the svg entry, tsv, focus outside read as
    button 0.

### Perf (smoke, PC Linux, load under 1, 9 alternating rounds, median; ratio = Pruv / hand)

| Cell | rs/rust M (1e4) | rs/rust L (1e6) | rs/llvm M (1e4) | rs/llvm L (1e6) |
|---|---|---|---|---|
| `kind_of` over names | 0.941 | 0.989 | 1.099 | 1.090 |
| `guest_page_number_of` + `audio_ctx` | 0.999 | 1.004 | 1.150 | 1.132 |
| `dialog_session`, one session of n events | 0.694 | 0.824 | 1.023 | 1.260 |

Allocations and peak heap are equal in every cell (0 and 0 B; the dialog session has 1 allocation of 160000 B at M and
16000000 B at L). Every time cell over 1.0x is open (LMAPAAC-P1..P7). The rs/llvm scalar guards were 2.2-2.3x on
2026-12-04 (other machine state and the older link step) and are 1.13-1.15x now; which change moved them was not
isolated.

## Gaps

- LMAPAAC-G1: `Vec<Event>` cannot be an enum with payloads (`Press` / `Click(button)`) at an entry
  (`type/entry_signature`), so `Input` carries a `Click` variant.
- LMAPAAC-G2: a record result `{ first: Option<usize>, actions: Vec<KeyAction> }` is refused on rs/llvm
  (`codegen/small_int_unsupported`), so the first focus is a second entry.
