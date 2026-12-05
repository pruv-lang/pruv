# Terminal hooks and session file inputs

This L3 cell ports the selected parts of Lair commit `9f9b2ef1`.
`hand/termhook.rs` is the Rust baseline and `root.pruv` is the Pruv port.
`pruv.json` declares the standalone module. `judge.mjs` checks pinned source
lines before running the TypeScript functions with their types erased and small
schema and error adapters. `harness.rs` runs either implementation on the same
fixtures. `run.py` generates the fixtures, builds both back ends, and runs the
case, mutation, and performance cells.

The host extracts strings from JSON, maps missing and non-string text to empty
text, and handles the terminal object. The parser host chooses the first
non-nullish event-name field. When normalization produces an empty name, it
discards the entire event. JSON parsing, terminal event I/O, and Valibot
integration stay on the host.

## Codes and updates

| Value | Codes in order |
| --- | --- |
| Event | 0 unknown, 1 sessionstart, 2 userpromptsubmit, 3 posttooluse, 4 permissionrequest, 5 notification, 6 stop, 7 stopfailure, 8 agentturncomplete, 9 sessionend |
| Session selection | 0 none or first candidate invalid, 1 session_id, 2 sessionId, 3 thread-id |
| Prompt selection | 0 none, 1 prompt, 2 last input message |
| Terminal state | 0 absent, 1 working, 2 waiting, 3 asking, 4 ended |
| Started | 0 absent, 1 false, 2 true |
| Filter field type | 0 absent, 1 expected type, 2 other type, including null |
| Filter result | 0 accepted, 1 query, 2 source, 3 kind, 4 hideBroken, 5 unused, 6 forRestart |
| Unused targets | `[0, ...indexes]` keeps first occurrences, `[1]` empty, `[2]` over 500, `[3]` invalid |

The event result gives the new started and state codes. With `set_cli`, the
host writes the selected session. With `state_at_set` or `done_set`, it writes
`now` to the respective field. With `set_last`, it copies the selected prompt
span or removes the field when the span is empty. With `first_prompt`, it
returns the original prompt. `changed` tracks observable field changes,
including transitions from an absent field to false or an empty string.
Span indexes are UTF-8 byte offsets. Text length limits use UTF-16 units.

## Known differences

| ID | Case | Spec used by the judge |
| --- | --- | --- |
| KD-1 | Lair coerces a non-nullish non-string event name with JavaScript `String` | The host supplies empty text |
| KD-2 | Lair removes ECMAScript whitespace and lowercases Unicode in event names | Remove hyphen, underscore and ASCII whitespace, then lowercase ASCII |
| KD-3 | Lair may slice a supplementary character after its high surrogate | Drop the entire character and recompute the last-prompt change |
| KD-4 | Lair trims ECMAScript whitespace from filter queries | Trim ASCII whitespace |
| KD-5 | Lair lowercases Unicode in an unrestricted copy key | Lowercase ASCII. Validated target IDs are ASCII |
| KD-6 | Lair accepts row objects and has no unequal-vector call | Unequal parallel vector lengths return `[3]` |

The wire carries UTF-8 strings. JSON with an input lone surrogate falls
outside that text domain. KD-3 covers a lone surrogate *produced* by Lair
from valid UTF-8 input.

## Proof coverage

Vector string parameters have no per-element `forall` requires. The status
contracts pin empty inputs, over-limit inputs, and a valid singleton with a
one-byte name. Loop proofs cover increasing kept indexes. The event proof pins
the output flags and the change calculation outside prompt replacement.

| Gap | Proof coverage |
| --- | --- |
| LMAPDT-G2 | Set membership across loop iterations limits the first-occurrence proof. Cases and the duplicate mutant cover the behavior. |
| LGCF-E1 | Contracts cannot call the loop-based span function to specify the event's last-prompt comparison. Cases cover that borrowed comparison. |

`copy_key` and event normalization reserve headroom for the catalog's
four-byte scalar-push precondition.

## Run

From the repository root, optionally set `PRUVC_RS` to an existing compiler
and `PRUV_CLANG` to the clang to use for LLVM. `--lair-copy DIR` reads the
pinned files from a plain tree with the original `src/` paths. Without it
the driver reads the pinned objects with `git show`.

```sh
python3 bench/l3/termhook/run.py --only cases --hand-only
python3 bench/l3/termhook/run.py --only cases
python3 bench/l3/termhook/run.py --only mutants
python3 bench/l3/termhook/run.py --only perf --rounds 2
```

With no selector the driver runs all cells. Performance cells are smoke
measurements with alternating implementation order. Each round includes
2,000 calls over 500 targets, a 1 MiB prompt with whitespace-only lines before
the usable line, and a small event-name normalization workload.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 4.8-6.9 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | targets | 0.884 (0.880-0.927) | at or under hand |
| rs/rust | prompt | 0.591 (0.588-0.595) | at or under hand |
| rs/rust | normalize | 1.076 (1.067-1.085) | over hand in every run |
| rs/llvm | targets | 1.088 (1.067-1.094) | over hand in every run |
| rs/llvm | prompt | 0.580 (0.577-0.584) | at or under hand |
| rs/llvm | normalize | 1.160 (1.135-1.168) | over hand in every run |
