# LMAP-MA / LMAP-ABR migration input readers

The 31 `migrate-*` and 4 `import-*` input readers of Lair at `dc75b4738`, written as Rust-shaped Rust (`hand/migratein.rs`) and ported fn by fn to Pruv (`root.pruv`). The identifier and UTF-16 byte walks follow [viewinput](../viewinput).

## Judged source

`run.py` checks 14 ranges (234 lines) by line number and sha256 before the judge runs. No Lair line is copied into this folder.

| Source | Lines | Facts |
|---|---|---|
| `src/backend/inputs/migrate.ts` | 17–229 | the schemas and `MIGRATE_INPUTS` |
| `src/shared/requests/migrate.ts` | 320–324, 336, 697 | row / thread caps 200 / 100, rules and memory item caps 60, paste text 262,144, suggest-add 10, paste apps |
| `src/shared/requests/migrate-archive.ts` | 14 | archive import cap 1,000 |
| `src/backend/inputs/common.ts` | 89–91, 94, 96, 100–101, 103 | `fits` and the id, session, engine, account and path schemas |
| `src/backend/inputs/mcp.ts` | 43–44 | MCP import keys schema |
| `src/backend/requests/common.ts` | 71 | UUID pattern |
| `src/shared/contracts.ts` | 466 | engine ids |
| `src/shared/input-limits.ts` | 3 | path cap 8,192 |

The account predicate follows [acctname](../acctname).

## Shapes

The host turns the raw request into typed fields; each reader returns `Result<keep, fail>`.

| Input | Type |
|---|---|
| a text field | `TextField { Absent, Text(String), Null, Other }` |
| an integer field | `NumField { Absent, Int(i64), Other }` (large integral values are clamped on the wire within the same sign and threshold class) |
| a boolean field | `FlagField { Absent, True, False, Other }` |
| whether a list is an array | `ListShape { Absent, NotArray, Array }` |
| list elements | `Vec<Row>`, `Vec<Thread>`, `Vec<MemoryItem>`, `Vec<PathItem>`, `Vec<CommonEngine>`, `Vec<String>` |
| choices | `Engine`, `CommonEngine`, `PasteApp`, `Scope`, `Decision`, `SourceKind` |

| `Ok` value | Meaning |
|---|---|
| `()` | accepted, no optional field to keep |
| `OffsetKeep`, `ConversationsKeep`, `ReadKeep`, `RulesKeep`, `StartKeep` | which optional fields the caller keeps |
| `SourceKind` | memory apply: row or paste |
| `DecideRead` | cancel, discard, confirm, confirm with account |

| Failure enum | Variants (first failing field) |
|---|---|
| `ScanFail` | `Id`, `RowId`, `Key`, `Offset` |
| `McpFail` | `Id`, `RowId`, `Keys` |
| `RulesFail` | `Id`, `RowId`, `Key`, `Keys`, `Engines` |
| `MemoryFail` | `App`, `Text`, `Offset`, `Source`, `Items`, `Item` |
| `ArchiveFail` | `Offset`, `SourceId`, `Conversation`, `From`, `Paths` |
| `RunFail` | `Id`, `Rows`, `Row` |
| `RecordFail` | `RunId`, `Offset` |
| `ImportFail` | `Session`, `Request`, `To`, `ToAccount`, `Summarizer`, `SummarizerAccount`, `Compaction`, `Decision` |

## Where Pruv differs from the hand

`--only structure` compares types and fns (signatures and the count of loops, ifs, matches, returns and comparisons). Only these entry shapes differ, because the language refuses the hand's shape:

| Hand | Pruv | GAPS row |
|---|---|---|
| `Row { threads: RowThreads }` with a `Vec<Thread>` payload | `Row { threads: ThreadList }` holding a count; `work_run` takes one flat `Vec<Thread>` and keeps a cursor | LMAPPLAN177-G1 / 178-G1 (entry part) |
| `memory_apply(&MemorySource, …)` | `Option<SourceKind>` and the source's fields as params | LMAPPLAN185-G1 |
| `rules_apply(…, &CommonEngines)` | `EnginesShape` and a plain `Vec<CommonEngine>` | LMAPPLAN177-G1 / 178-G1 (entry part) |

## Run

```sh
python3 bench/l3/migratein/run.py                    # structure, cases and perf on both back ends, mutants
python3 bench/l3/migratein/run.py --only structure
python3 bench/l3/migratein/run.py --only cases       # add --hand-only for rustc + Node only
python3 bench/l3/migratein/run.py --only mutants
python3 bench/l3/migratein/run.py --only perf --rounds 5
```

Sources come from `git show` in `LAIR_REPO` (default `~/Projects/lair`). On a machine without that repository, run `work/gapfix14c7/prep_lair_copy.py bench/l3/migratein` where the repository is and pass `--lair-copy bench/l3/migratein/gapfix14c7_lair`.

## Results (2026-12-11)

- Cases: 3,213 (3,072 generated with seed 2026 and 141 fixed boundary cases), 0 unexplained differences against Lair on hand and Pruv, rs/rust and rs/llvm; 0 typed results differ between hand and Pruv (Mac).
- Structure: 0 unlisted differences; 31 types, 79 fns (Mac).
- Mutants: 14/14 killed; the verifier rejects 12, and with `--no-verify` a case kills all 14 (Mac, rs/rust).

Perf smoke, not a counted measurement: PC Linux (WSL, load 0.2), branch `62616aa9` plus this re-port, 5 alternating rounds. Time is median Pruv/hand. Max RSS is 1.000x in every cell. Each cell over 1.0x has its own row (LMAPABR-P1 to P11) in the main tree's GAPS list.

| cell | rs/rust | rs/llvm |
|---|---|---|
| thread list M (50) | 1.305x | 1.433x |
| thread list L (100) | 1.388x | 1.500x |
| rules apply M (30 keys) | 1.349x | 2.525x, 1 alloc of 16 B per call (hand 0) |
| scan continue tiny | 1.006x | 0.947x |
| memory apply M (30 items) | 1.085x | 1.091x |
| archive import L (1,000 paths) | 1.034x | 1.612x |

Causes, read from the generated code: on rs/rust the public entry walks every element to check text lengths against 2^40; on rs/llvm each record element is read through a binding loader, and `rules_apply` copies its `Vec<CommonEngine>` into a new Vec on each call.

UTF-16 contracts pin ASCII and short-byte boundaries. The comparison cases check non-ASCII limits.
