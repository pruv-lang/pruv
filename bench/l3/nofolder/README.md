# nofolder (LMAP-BU): no-folder chat paths

The pure pieces of Lair `src/backend/no-folder.ts` at **e148099a**, plus the two names of
`src/shared/no-folder-names.ts`. Hand Rust (`hand/nofolder.rs`) came first. `root.pruv` is the Pruv port, with the same
19 fns in the same order. Node is used only as the output judge.

## Pieces

| Lair (e148099a) | fn(s) | note |
|---|---|---|
| no-folder-names.ts l5 `NO_FOLDER_CHATS_DIR`, l8 `NO_FOLDER_LEGACY_DIR` | `no_folder_chats_dir`, `no_folder_legacy_dir` | constants as fns (LMAPAL-G2) |
| l14 `FOLDER_NAME` | `folder_span` (private), `folder_name` | `/^[A-Za-z0-9_-]{1,128}$/` over a byte span |
| l32 `noFolderName`, shape verdict | `fold_eq` (private), `name_as_is` | sha256 stays on the host |
| l38 `chatKey` | `chat_key` | `${root}\0${name}` |
| l88 `rootCandidate` | `is_sep`, `root_candidate` (private, record `Candidate`), `root_kind`, `root_dir`, `root_has_name`, `root_name` | one entry per field (LMAPAH-G1) |
| l104 `isNoFolderPath`, name part | `own_name` | `join` / `inside` / `resolved` stay on the host |
| l113 `noFolderCanonical`, pure branch | `canonical_choice` | 0 root, 1 cached, 2 join(root, name), 3 resolved legacy |
| l125 `rebaseNoFolder`, per value | `rebase_mode`, `rebase_value` | the host loops over relocations and delegations |
| l171 `removeNoFolder`, guard and key match | `folder_name`, `key_has_name` | `key.endsWith(\`\0${name}\`)`; Map and `rm` stay on the host |
| l183 `withoutFolderPlace` | `keeps_folder_place` | the host copies the object |

The host keeps these parts: `node:path` (`join` / `dirname` / `basename`, which depend on the platform), `resolved` /
`inside` / `registerNeutralFolder` from broad-scope, the `prepared` / `chats` Maps (LG-16), sha256, and `mkdir` / `rm`.
The hot paths compare the two names byte by byte. They never call a text-constant fn per element (STR-LIT-1 /
LMAPBJ-A1). Text is UTF-8 and is scanned as bytes. Separators and both names are ASCII, so byte offsets give the same
cuts as UTF-16 offsets. The `root_dir` / `root_name` cuts are next to an ASCII separator or at an end, so the
`is_char_boundary` guard never fails.

## KD-2: none

`toLowerCase()` is compared with an ASCII fold. No difference is possible here, for two reasons. First, the only
non-ASCII chars whose lower case is ASCII are U+0130 → `i̇`, which keeps a non-ASCII U+0307, and U+212A (Kelvin) → `k`.
Second, neither name contains a `k`. The cases include U+0130, U+212A and U+017F inside both names. `spec.ts` is the
same text as `lair.ts`, and the judge reports 0 KD rows.

## Judge

`run.py` copies the exact Lair lines into `work/lair/lair.ts` and asserts each range by first line number, first-line
text and sha256 prefix:

- no-folder.ts l13-40, l42-49, l84-140, l171-189
- no-folder-names.ts l4-5, l7-8

The imports (l5-11) are not copied. A glue tail stands in for them, using visible formulas:

- `createHash` returns a set digest.
- `join` gives `J(a,b)`, or `a/b` for removal cases.
- `resolved` gives `R(p)`.
- `inside` records its first argument and answers false.
- `rm` records the path.
- `mkdirSync` throws (no case reaches it).

No node:crypto, node:fs, node:path or broad-scope module is loaded. `harness.rs` does the host part with the same
formulas, once for both lanes.

Case kinds:

- C: constants.
- F: `FOLDER_NAME.test`.
- N: `noFolderName` keeps the id.
- K: `chatKey`.
- R: `rootCandidate`.
- O: `isNoFolderPath` own name.
- Z: `noFolderCanonical`.
- B: `rebaseNoFolder` session.
- X: `removeNoFolder` keys and removed path.
- W: `withoutFolderPlace`.

## Run

```
python3 bench/l3/nofolder/run.py                  # structure, cases on rs/rust + rs/llvm, mutants, perf
python3 bench/l3/nofolder/run.py --only cases     # or mutants / perf
python3 bench/l3/nofolder/run.py --lair-copy DIR  # DIR holds src/backend/no-folder.ts and src/shared/no-folder-names.ts at e148099a
```

## Results (Mac, 2026-12-04)

- structure: 19 fns in root.pruv, 19 in hand, same names in the same order.
- cases: 24,138 (C 1, F 641, N 641, K 606, R 10,371, O 10,371, Z 681, B 800, X 24, W 2). rs/rust 0 and rs/llvm 0
  unexplained differences. KD 0.
- mutants: 19/19 killed (16 detected by cases, 3 rejected by `ensures`). Two first-draft mutants were equivalent and
  were replaced:
  - fold to `[`: no name holds `{`.
  - `rebase_mode` equal branch → rebase: with old == current, mode 2 gives the same values.

## Perf

Mac only, PC remeasure owed. The PC Linux lane is off by user order. Mac load averages were 60-95 during the runs.
Hand and Pruv are timed in alternation, round by round, and the side that goes first alternates too. Values are the
median; ratio = Pruv / hand.

| cell | M | L |
|---|---|---|
| root: `root_kind + root_has_name` | 1 path × 1,000 | 10,000 paths |
| name: `name_as_is` | 1 id × 1,000 | 10,000 ids |

A single call is under the timer's resolution, so each M round is 1,000 back-to-back calls on one input.

- L paths are a mix: chat folders under the root (posix, and Windows `\` with mixed case and a trailing `\`), the
  root, the legacy folder, and other project folders.
- L ids are a mix: uuid-like ids, ids with a `.`, and the two reserved names in mixed case.

| back end | cell | M (21 r / 41 r) | L (21 r / 41 r) | allocs | gate |
|---|---|---|---|---|---|
| rs/rust | root | 0.852 / 0.836 | 0.944 / 0.919 | 0 / 0 | on, ok |
| rs/rust | name | 1.004 / **1.095** | **1.051** / **1.119** | 0 / 0 | off (LMAPAY-P1), noisy |
| rs/llvm | root | 0.859 / 0.888 | 0.585 / 0.573 | 0 / 0 | on, ok |
| rs/llvm | name | **1.108** / 0.414 | 0.413 / 0.186 | 0 / 0 | off (LG-LLVM-8 / LMAPAY-P1), noisy |

The name cells move between runs: rs/llvm M went from 1.108 to 0.414. No lane allocates. These are Mac numbers taken
under load, so they are recorded and cited, not worked around. The PC lane owes a remeasure.

## Gaps cited (not worked around)

- LMAPAH-G1: the `rootCandidate` record is one entry per field.
- LMAPAL-G2: constants are fns.
- STR-LIT-1 / LMAPBJ-A1: names are compared directly in the hot loops.
- LG-16: Maps stay on the host.
- LMAPAM-P1: relocation and delegation lists stay on the host and are passed per value.
- LG-LLVM-8 / LMAPAY-P1: cells over 1.05 are off the gate.
- KD-1/KD-2: the ASCII fold is a KD-2 "none" row.
