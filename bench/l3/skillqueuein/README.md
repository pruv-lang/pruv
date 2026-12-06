# LMAP-MB skill and session-list input validation

Rust and Pruv ports of the schemas and 22 requests in Lair commit `b7af0679`,
`src/backend/inputs/skills.ts:1-99` and `src/backend/inputs/session-list.ts:1-66`.
The Node judge checks the pinned TypeScript source against the recorded line
numbers and contents, and injects a minimal Valibot to compare the objects the
read functions return.

| Check | Source |
|---|---|
| Skill ID and custom skill ID | `inputs/skills.ts:13-16`, `src/backend/input-limits.ts:8` |
| Language and engine list | `inputs/skills.ts:17-18,24-25`, `src/backend/requests/skills.ts:51`, `src/shared/contracts.ts:472` |
| Translate target 200 chars, fingerprint 800 chars | `inputs/skills.ts:10,49-59` |
| File path and restore key 1-4096 chars | `inputs/common.ts:42,117`, `inputs/skills.ts:35` |
| Turn limit 1-100,000, queue edit 50,000 chars, read-through stamp 40 chars | `inputs/session-list.ts:9-19`, `inputs/common.ts:39` |
| UUID | `src/backend/requests/common.ts:71`, `inputs/common.ts:94-96` |

`inputs/` paths in the table are under `src/backend/`. The UUID check and the
UTF-16 length count reuse the byte walk from `bench/l3/viewinput`. A custom
skill ID accepts 36 ASCII hex digits and hyphens. Node passes each field's
type and presence, option match, integer value and date-parse result. The
engine array passes its original length and its real elements separately, so
holes in a sparse array are skipped. Lone surrogates travel as the UTF-8
replacement character; length and verdict are the same and the returned object
is assembled from Node's original string.

Verdict 0 is reject and plain accept is 1. A translate run adds 1, 2 or 4 to
accept code 1 when `stop`, `target` or `fingerprint` is kept. A snapshot and an
end-temporary request return 2 when they keep `recordScope` and `stop`
respectively. `readRecordScope` runs the original
`src/backend/session-record-view.ts:71-79` in Node. Custom skill registration
accept codes 1, 2, 3 mean scope omitted, global and project; global ignores the
project ID. An invalid target, fingerprint or recordScope is dropped, not
rejected.

## Running

```sh
python3 bench/l3/skillqueuein/run.py --lair-copy .lair-pin --only cases --hand-only
python3 bench/l3/skillqueuein/run.py --only cases
python3 bench/l3/skillqueuein/run.py --only mutants
python3 bench/l3/skillqueuein/run.py --only perf --rounds 7
```

`.lair-pin` at the repository root is the default source path. The hand-only
comparison needs Node and rustc. The Pruv comparison, six mutants and perf use
the shared L3 supervisor and compiler. The perf cells are translate run M,
custom-skill engines list M and end-temporary; each runs one million calls per
round and prints the median Pruv/hand ratio.

## Results (smoke, PC Linux)

3,797 cases, 0 unexplained differences on rs/rust and rs/llvm, hand and Pruv
lanes. Mutants: 6/6 killed by the verifier. Perf is smoke only (7 rounds), not a
counted measurement; every cell over 1.0x is owed to REMEAS-n.

| cell | rs/rust | rs/llvm |
|---|---|---|
| translate-run verdict M | 0.927x | 0.942x |
| custom engines list M | 0.957x | 2.087x |
| tiny end-temporary verdict | 0.947x | 1.274x |

The rs/llvm engines-list cell is the known literal `string_eq` cost
(LMAPBZ-P1, LMAPCH-P1), the same loop shape as the hand `==` chain.
UTF-16 contracts pin ASCII boundaries; non-ASCII boundaries are checked by the
Node comparison (LGCF-E1). Pruv string indices use `i64` as in `viewinput`;
Rust uses `usize` and `u8`.
