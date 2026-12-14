# Automation effect gate

Shadow of Lair `src/backend/automation/effect-gate.ts` at
`83dad069e3e24d5f852730adfaa91eec2cee399d`. The actor and row declarations
come from `shared/requests/history-actions.ts` via `backend/store-automation.ts`.
The label limit is 60 UTF-16 units in `shared/automation-ops.ts`.

## Reproduce

Use Python 3.9+, Node 26, Git, tar, rustc and clang 22. From this directory:

```sh
python3 run.py --pruvc "$HOME/Projects/pruv/pruvc-rs/target/release/pruvc" --lair "$HOME/Projects/lair" --check-gaps --smoke
```

Override clang with CLANG. Both flags are optional. The driver archives
only the gate and limits module into a temporary directory in ignored
`work/`. Node strips their types and substitutes deterministic UUID and log
imports. The original exports run with a supplied clock, append and update.
The driver verifies the root separately with `--emit rs` and `--emit ll`,
then links the same Rust test harness against hand Rust, emitted Rust and
LLVM with the C runtime. No Cargo build or service access is needed.

## Expected transcript

Each of 1,017 cases has independent gate and intent recorders. Each line
lists calls in order, including attempted writes that return false or throw.
There are 385 direct preparations (P), 1,019 append calls (A), 334 updates
(U) and 120 log calls (L). The judge compares SHA-256 per case and exact
bytes including LF across the full stream. The expected stream hash is
`494c902151013c005fcc9c5a34fb9e07fdc28e76a5b810cd07a04df51457f486`.

The fixture transport records every actor variant, optional field and
result. It preserves binary64 bits, including negative zero, before and
after filtering. Missing values use a distinct marker. The action output
uses UTF-16LE bytes because the original action slice keeps a dangling
high surrogate. Target and label slices discard it. Inputs are Unicode
scalar strings and integer milliseconds in the full valid JS Date range.

Cases include the original four-key numeric group from `932531542`, absent
optional fields, a complete modern record, each of 17 known keys with
18 value choices, unknown keys, non-objects and allow-list outsiders.
Text includes empty and long strings, Korean, emoji at all three limits,
all ECMAScript whitespace and non-whitespace controls. Delayed whitespace
emission preserves a space that lands exactly at the label cut. Dates
include both extrema, leap day, the epoch and signed extended years.
Failure sequences mix append refusal, append and update exceptions, logger
exceptions, no settlement and repeated settlements across both recorders.

## Boundary

`gate.pruv` owns every decision. `Args` is a typed projection of the input
onto the known keys. Each slot retains boolean, number, text or other.
The host never classifies finiteness or validates the string choices.
`Recorder.record` uses a separate recorder for each closure. In before mode
it writes Unknown and keeps the ID only on append success. Each returned
Intent can settle once, even if the first result is Unknown. A log request
is the final side effect of a failure. Its answer cannot affect state or
output, so the TS logger can throw and the model only emits the call.

The product and hand reference both use owned rows. Two direct host
entry forms have compiler gaps. Both product methods still run in Pruv.
`root.pruv` is test-only. It copies action units to bytes after clipping
and passes state by value around the actual mutable methods. No trusted
Rust function implements product logic. Run `--check-gaps` to compare
the negative diagnostics with the JSON files in `gaps/`.

| ID | Repro | Direct entry restriction |
| --- | --- | --- |
| SHADOW-EFFGATE1-G1 | row.pruv:2 | Both backends reject the record result combining [u16] and Option<String> with entry_signature |
| SHADOW-EFFGATE1-G2 | settle.pruv:4 | LLVM rejects an inout state holding the intent and recorder with unsupported_type. Rust accepts it |

## Structure and timing

The driver compares the 14 type declarations and 10 signatures after
normalizing borrow, move and receiver syntax. It checks loop counts,
allocation sites and product calls before timing. Manual review covers
field moves and branch-local ownership. Each row has zero differences.

| Pruv / Rust | Function | Ownership, loops and allocations |
| --- | --- | --- |
| 3 / 86 | scalar | Borrow one value, return a scalar, no allocation |
| 61 / 94 | summarize | Borrow Args, 13 fixed scalar checks, copy up to three accepted strings |
| 99 / 141 | clip_action | Borrow text, one UTF-16 loop into a growing u16 vector |
| 110 / 152 | space | Integer predicate, no allocation |
| 116 / 156 | clip | Borrow text, one scalar loop into a growing string |
| 143 / 183 | iso | Integer arithmetic and padded writes to one 27-byte capacity string |
| 189 / 219 | prepare_effect | Consume effect and ID, move actor and key, borrow text and args for builders |
| 210 / 257 | report | Mutable recorder, one flag, no allocation |
| 218 / 263 | record | Mutable recorder, consume effect and ID, copy ID only for accepted intent |
| 236 / 297 | settle | Mutable intent and recorder, take ID, borrow optional label, move normalized text |

The optional **smoke, loaded** run times only summarize on the first
full-field case. Each sample has 1,000 warm-ups and 50,000 calls, with
10 alternating pairs per backend. Input creation, result serialization
and the row adapter are excluded. The native binding is included.
Only paired medians at or above 1.5x hand Rust are flagged.
