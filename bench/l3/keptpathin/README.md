# keptpathin

Pure rules from Lair `b7af0679` in `src/backend/kept-files.ts` and
`src/backend/temp-area.ts`.

## Step 0

- ASCII regexes and reserved IDs become UTF-8 byte predicates.
- The path filter scans both separator types. The normalizer walks component
  spans, consumes the absolute base prefix if present, and builds one result.
- Parent lstat exceptions become ordered host facts and a verdict code.
- UUID input is typed text. The host retains runtime type checks and errors.
- Strict containment uses the host's relative text and a platform flag.
- Entry counts, file sizes and budget totals arrive as host integers. A flag
  represents a finite budget. Filesystem operations, hashing, alias detection,
  and aggregation stay on the host.

## Running

```sh
python3 bench/l3/keptpathin/run.py --only cases --hand-only --lair-copy /path/to/lair-tree
python3 bench/l3/keptpathin/run.py --only cases --lair-copy /path/to/lair-tree
python3 bench/l3/keptpathin/run.py --only mutants --lair-copy /path/to/lair-tree
python3 bench/l3/keptpathin/run.py --only perf --rounds 5
```

The source tree must contain both pinned TypeScript files under `src/backend/`.
Without `--lair-copy`, the runner reads them with `git show` from the local
Lair checkout. The Node judge asserts the selected source lines individually
and runs their pure bodies with real `path.posix` or `path.win32` operations.
The parent walk uses a fact-backed lstat stub. `--seed` and `--random` control
the generated cases. Pruv uses the supervisor driver on rs/rust and rs/llvm.

Positions and lengths use `usize` in both implementations. Pruv casts at
string indexing and subview boundaries (SPEC R-6p-5, LMAPKO-G1). The
lowercase-hex predicate follows `bench/l3/viewinput` with a byte argument.
The host supplies nonnegative used-byte totals, sizes and counts within
JavaScript's safe integer range for the judged inputs.

## Results

macOS, Node v26.4.0, optimized hand Rust against the pinned Node oracle:

| Seed | Random iterations | Cases | Unexplained | Known differences |
| --- | ---: | ---: | ---: | ---: |
| 2026 | 650 | 4,592 | 0 | 1 |
| 7 | 1,000 | 6,692 | 0 | 1 |

PC Linux (pinned Lair tree, 5 rounds): 4,592 cases, 0 unexplained, 1 known
difference on hand-only, rs/rust and rs/llvm. 8/8 mutants killed (4 by the
verifier, 4 by cases). Smoke, hand vs Pruv: rs/rust `relative_path L` 1.12x,
`safe_id_ok M` 1.08x, `uuid_ok tiny` 0.97x; rs/llvm 0.99x, 0.86x, 0.96x.
Smoke only, owed to REMEAS-n.

## Known differences and contract coverage

| Row | Scope |
| --- | --- |
| KD-1 | The host supplies an absolute, normalized base. Cwd-relative bases and Windows drive, UNC, and device paths are outside the judged range for `relative_path`. `strictly_below` checks Windows absolute forms in host-supplied relative text. Windows absolute prefix comparison in `relative_path` is judged on ASCII paths. |
| KD-2 (LMAP-H KD-2) | The `.git` filter folds ASCII bytes. Node uses Unicode `toLowerCase()`. The judge checks that both mappings agree on `.git` membership for each fixture component and treats divergent inputs as outside the judged range. Both implementations use ASCII regex semantics for ID, blob and UUID checks. |
| KD-3 | On Node v26.4.0, drive-less Windows `relative` can return `..Workspace\leaf` from `\Work` to `\Workspace\leaf`. Lair's string check accepts that value. The port enforces component containment. The judge checks the specific Node result and the port's empty result. |
| LMAPKF-C1 | Blob and UUID contracts pin rejected lengths. The path contract pins empty input and bounds output size. These contracts admit an always-rejecting implementation. The Node cases check accepting values, complete path contents, and the regex rules. Safe ID and strict containment contracts also pin acceptance of `a`. The walk contract pins the empty and singleton cases. Reserved names, remaining path boundaries, and mixed-list order are checked by execution. |
