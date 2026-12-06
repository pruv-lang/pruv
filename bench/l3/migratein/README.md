# LMAP-MA migration input checks

Ports Lair `src/backend/inputs/migrate.ts:17–229` at `b7af0679`, including the 31 `migrate-*` readers and four `import-*` readers in that block. The matching schema verdicts are public alongside the request verdicts.

| Source | Facts checked |
|---|---|
| `src/backend/inputs/migrate.ts:17–66` | ID, offset, thread, rule, memory, archive and import shapes |
| `src/shared/requests/migrate.ts:320–324,336,697` | Row/thread caps 200/100, rules and memory item caps 60, memory paste 262,144 UTF-16 units, suggest-add cap 10, memory app choices |
| `src/shared/requests/migrate-archive.ts:14` | Archive import cap 1,000 |
| `src/backend/inputs/common.ts:89–103`, `src/shared/input-limits.ts:3` | Schema predicates and path cap 8,192 UTF-16 units |
| `src/backend/requests/common.ts:71`, `src/shared/contracts.ts:472` | UUID byte pattern and engine choices |

The identifier and UTF-16 byte walks follow [viewinput](../viewinput). The host passes UTF-16 lengths for other length-only fields, Node’s absolute-path flag, and the result of the pinned MCP key schema. The account predicate comes from [acctname](../acctname) because the supplied pin omits `src/backend/accounts.ts`. Integer facts use `Number.isInteger`. Large integral values are clamped on the wire within the same sign and threshold class, and the assembled request keeps the original number.

Verdict 0 rejects. For ordinary accepted shapes the code is 1 plus a keep mask, in optional-field order. Memory source codes 1 and 2 select row and paste. Summary decision codes 1, 2, 3 and 4 select cancel, discard, confirm and confirm with account. The host passes child verdicts into parent entries and reconstructs only known fields. Thread lists use two borrowed slices of lengths. Key lists and nested child verdicts also use borrowed scalar slices.

The judge asserts each copied source line, strips the TypeScript annotations and evaluates the original readers with a minimal Valibot stand-in. It compares the complete assembled output, including missing versus present optional fields.

```sh
python3 bench/l3/migratein/run.py --lair-copy .lair-pin --only cases --hand-only
python3 bench/l3/migratein/run.py --only cases
python3 bench/l3/migratein/run.py --only mutants
python3 bench/l3/migratein/run.py --only perf --rounds 7
```

The default pin is `.lair-pin` at the repository root. The hand lane needs Python, rustc and Node with `stripTypeScriptTypes`. The Pruv lanes use the shared L3 supervisor and configured compiler. The four smoke cells run one million calls per round and report median Pruv/hand ratios for thread lists of 50 and 100 items, rules apply with 30 keys, and scan continue.

Results (PC Linux): 3,072 cases, 0 unexplained differences on rs/rust and rs/llvm, hand and Pruv lanes. Mutants: 7/7 killed by the verifier. Perf is smoke only (PC Linux, 7 rounds), not a counted measurement; every cell over 1.0x is owed to REMEAS-n.

| cell | rs/rust | rs/llvm |
|---|---|---|
| thread list M | 0.954x | 0.703x |
| thread list L | 0.930x | 0.999x |
| rules apply M | 1.906x | 0.608x |
| scan continue tiny | 0.990x | 0.978x |

The 1.9x rules-apply cell on rs/rust comes from the hand `all_in` using `iter().all`, which has no per-element bounds check. With an indexed loop in the hand lane the ratio drops to 1.03x, so the gap is loop shape, not the verdict logic. UTF-16 contracts pin ASCII and short-byte boundaries. The comparison cases check non-ASCII limits.
