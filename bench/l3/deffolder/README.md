# Project default folder name and default-folder pick

This piece (LMAP-NR, re-ported by LMAP-ACJ) ports the pure parts of Lair `src/backend/project-default-folder.ts` at
commit `dc75b4738`: `defaultFolderName`, `DefaultFolderPick` and `defaultFolderFor`. Judged lines: 17, 20-24, 27-31 and
38-74. `run.py` cuts them from the Lair copy, asserts each range by number and sha256, and `judge.mjs` runs that
TypeScript (types stripped) with fake `samePath` / `canonicalPath` / `randomUUID`. No Lair source is stored here.

Host (not ported): NFC normalisation, `samePath` / `canonicalPath` and their real-path file access (the host passes the
`exact` / `real` flags), dropping the owner's own project from the other projects' default ids, `randomUUID`, building
the new `SessionFolder` and the linked `Project`, the `ownerReal` lazy memo.

## Entries

| Entry | Inputs and results |
| --- | --- |
| `default_name(name: str) -> String` | `name` is the NFC form (host). Controls U+0000..U+001F, U+007F..U+009F and U+2028 / U+2029 become one space; the text is trimmed, cut before the code point that passes 60 UTF-16 units, trimmed again; an empty result is the Korean word for "project". |
| `pick_folder(default_id: Option<String>, folders: Vec<Candidate>, taken_ids: Vec<String>) -> Pick` | `Candidate { id, created_at, has_path, exact, real }`. `taken_ids` are the other projects' default ids, held as a `HashSet<ref str>` inside. |

`Pick` follows the TypeScript branches:

| `Pick` | TypeScript result |
| --- | --- |
| `Existing(at)` | the folder `defaultFolderId` names: `created: false`, `linked: null` (even when another project took it or it has no path) |
| `Exact(at)` | the earliest exact path match, linked |
| `Real(at)` | the earliest real path match, linked; only when there is no exact match |
| `Create` | a new folder (host builds it) |

"Earliest" is `createdAt`, then `id`.

## Known differences (KD)

- KD-1: NFC is the host's (LG-19); the judge passes `name.normalize('NFC')` and compares with Lair on the raw name.
- KD-2: UTF-16 units are counted once from the UTF-8 bytes. When the TypeScript cut would split a pair, Lair keeps a lone high surrogate (LMAPKJ-C1); the port keeps whole code points and trims again. The judge derives that expectation from Lair's own result (43 such names) and states it.
- KD-3: texts are well formed (`isWellFormed()` asserted).
- KD-4: `createdAt` / `id` order is byte order; the judge asserts ASCII (UTF-16 order differs for non-ASCII ids).
- KD-5: the white space set is spelled out (LMAPCF-G1: no Unicode category test); judged against Lair on every member and on look-alikes (U+180E, U+200B, U+2060 ...).

## Run

```sh
python3 run.py                    # structure, cases, perf and mutants on rs/rust and rs/llvm
python3 run.py --only cases       # also: mutants, structure, perf
```

The Lair repo is `$LAIR_REPO` (default `~/Projects/lair`), or pass `--lair-copy DIR`. The compiler is `$PRUVC_RS`
(default: this checkout's `pruvc-rs/target/release/pruvc`).

## Results

All checks ran on main `bdbe6125` plus the unidiff re-port and this change.

- Structure: 0 differences against the hand Rust (11 functions, 2 types).
- Cases: 1757 (4 fixed cases added: a taken default folder is still reused, and exact and real both true on one folder,
  each as list and map) on hand, rs/rust and rs/llvm, 0 unexplained differences.
- Mutants: 20, all killed on rs/rust and rs/llvm.

Performance smoke (PC Linux, 11 alternating rounds, Pruv / hand):

| Cell | rs/rust time | rs/rust peak heap | rs/llvm time | rs/llvm peak heap |
| --- | --- | --- | --- | --- |
| tiny (8 candidates, nothing taken) | 2.073 (44.5 / 21.5 ns) | no allocation | 2.206 (51.5 / 23.3 ns) | no allocation |
| M (1000 candidates, 500 taken) | 1.016 | 1.000 | 0.995 | 4.700 |

Max RSS is 1.000x in every cell. Causes: rs/rust tiny, the inline attributes emitted on the private helpers (LMAPACJ-P1);
rs/llvm tiny, `set_contains` hashes the key even when the set is empty (LMAPACJ-P3); rs/llvm M peak heap, the runtime
string map layout (LMAPACJ-P4).

## Gaps and guards

LMAPCF-G1 (Unicode white space), LG-19 (NFC, host), LMAPKJ-C1 (cut pair). `best` proves that its result is in range,
has a path and carries the flag asked for; `pick_folder` proves that no folders means `Create`; "not taken" and
"earliest" are judged by Node (LMAPJR-V1). The taken set is filled through a bound `ref str` (the direct
`vec_get` argument is `type/borrow_escape`). Guard: `push_span` checks the length bound and char boundaries.
