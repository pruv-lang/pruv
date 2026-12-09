# Memory result shapes (memresult)

Pinned Lair commit `f049c81ab`, files `src/remote/phone-shapes.ts` and `src/shared/i18n/wire.ts` (the judge checks both sha256 sums and asserts every cut line).

| Port | TypeScript lines |
| --- | --- |
| private `put_source`, `push_mem`, `push_mems` | phone-shapes.ts 1358–1364 (`memorySourceOf`), 1366–1378 (`memoryItemOf`) |
| private `owned_by_hidden`, `owned_opt`, `put_owner`, `is_hidden`, `is_session` | 1381–1383 (`ownedByHidden`), 1386–1388 (`memoryOwnerOf`) |
| `memory_session_ids_list` / `_log` / `_revisions` / `_candidates` / `_changed` / `_fail`, private `push_ids` | 1391–1393 (`memorySessionIdsOf`), 1396–1404 (`memorySessionIds`) |
| `memory_list_of`, `memory_log_of`, `memory_revisions_of`, `memory_candidates_of`, `memory_changed_of`, `memory_fail_of` | 1407–1461 (`memoryResultOf`), one entry per result kind |
| `put`, `put_int`, `put_bool`, `put_i18n`, `is_wire_text`, `WireText`, `ArgVal` | phone-shapes.ts 44–52 (`put`, `putI18n`); wire.ts 39–46 (`isWireText`); copied read-only from `bench/l3/phonequeue` |
| `lit`, `text_val`, `int_val`, `push_escaped`, `units`, `width` | copied read-only from `bench/l3/phonequeue` / `jsonkeep` |

The brief gave 1358–1461 as one range. The function ends in the pin are 1364, 1378, 1383, 1388, 1393, 1404 and 1461 (the brief's numbers were each one or two lines off), and the judge asserts these.

Each shaper returns the `JSON.stringify` text of the Lair `Json` object, keys in Lair's insertion order, in one pass into one reserved `String`. The id walks return `Vec<String>` in the order of `memorySessionIds`.

The host picks the result kind (the `CommonMemoryResult` union and its dispatch stay in the host) and calls the matching entry with `hidden: Vec<String>` (the port makes the `HashSet<ref str>` itself). Text fields arrive as UTF-8, counts as integers, enum fields (`scope`, `how`, `action`, `state`, `code`) as their names in `String` (the port only compares `scope` with `"session"`), `*?: true` flags as `bool` (false is absent). `usage.projects` arrives as `Vec<ProjUse>` in the key order of the JS object. `error` is a `String` and `errorI18n` a `WireText` after the `typeof` reads of `isWireText`.

| Shape | Reason |
| --- | --- |
| One entry per result kind (`memory_list_of`, `memory_log_of`, …) | An entry enum with `Vec` payloads (k1) or a record with a `Vec` of enums (k2) is refused: "field entries cannot have the collection type Vec<...>". Same split in hand. |
| `WireText { has_args, args }` | `Option<Vec<_>>` in an entry record is refused (GAPFIX11-D1). Same in hand. |
| `Source`, `Mem`, `Changed` hold `Option<record>` fields with scalar members | Accepted; no `Option<record with Vec>` anywhere. |
| `hidden` as `Vec<String>`, `HashSet<ref str>` built per call | The runtime set is the language's own set; on rs/llvm it is a runtime set (LMAPHW-P3). Hand uses `HashSet<&str>`. |
| `memory_fail_of` requires `len(error) <= 1000000` | The capacity reserve needs a bound on the error text. |
| Writes stop at 2^39 bytes (`lit`, `text_val`, …) | These guards prove the push bounds without per-element requires. The judged range never reaches them. Same in hand. |

## Known differences

| Row | What differs | Judge handling |
| --- | --- | --- |
| KD-PK | `usage.projects` is a JS object. Integer-like ids (`"1"`, `"20"`) come out first in numeric order, in both `Object.entries` and `JSON.stringify`. The port keeps the order the host passes. | Not generated: the judge's project ids are never integer-like, so Lair's key order equals insertion order. The host must pass `Object.entries` order. |
| KD-TN1 | Lone surrogates in text: Lair writes `\udXXX`, Pruv texts are UTF-8 and write U+FFFD. This port has no `cut`, so only the writer's escape path is concerned. | The judge keeps the spec lane (`toWellFormed`) next to the raw Lair lane and tags rows where they differ `KD-TN1`; any other difference is `KD-?` and fails the run. |
| KD-NF | No `f64` on rs/llvm (LG-26). | Every number in these results is an integer (`rev`, `seq`, `usage`, limits), so no f64 is needed. |

With Node type stripping, Rust, Clang, and an existing `pruvc-rs` binary:

```sh
cd bench/l3/memresult
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf` to select a check (`--random N` sets the number of random cases). Use `PRUVC_RS` or `CLANG` to select an installed compiler. Omitting `--lair-copy` reads the pinned files with `git show` in the local Lair checkout (`LAIR_REPO`). Generated files go in `work/`. The smoke perf cells are `memory_list_M` (500 memories, 50 hidden, 1e4 calls), `memory_list_L` (20000 memories, 50 calls), `memory_log_M` (2000 entries, 1e3 calls), `memory_candidates_S` (5 items, 1e6 calls) and `memory_ids_list_M` (500 memories, 1e4 calls).
