# LMAP-KY binary locator decisions

The reference is Lair commit **8bd72631**, `src/backend/engine-locate.ts`. The Node judge asserts the pinned source line positions and key expressions, extracts the four functions, strips TypeScript types with Node, and runs the extracted code against scripted host answers. Node's built-in POSIX and Windows `path.extname` judge byte spans.

| Reference | Entry | Decision |
|---|---|---|
| Node POSIX / Windows `extname` | `extname_span` | Half-open UTF-8 byte span, with `[0, 0)` for empty |
| Lair lines 96–114 | `classify` | Classify a resolved candidate |
| Lair lines 275–278 | `choice_attempt` | Success, retry, and error kind |
| Lair lines 318–321 | `native_verdict` | Windows ACP JavaScript shortcut or candidate classification |
| Lair lines 337–366 | `chosen_step` | One host action per stage of the chosen-path search |

## Run

From the repository root, use Node 26, Python 3, and Rust. Full runs also use the prebuilt Rust Pruv compiler and the LLVM tooling configured by the shared benchmark driver. Set `PRUVC_RS` and `PRUV_CLANG` to select installed tools.

```sh
python3 bench/l3/binverdict/run.py --only cases --hand-only --lair-copy "$LAIR_COPY"
python3 bench/l3/binverdict/run.py --only cases --lair-copy "$LAIR_COPY"
python3 bench/l3/binverdict/run.py --only mutants --lair-copy "$LAIR_COPY"
python3 bench/l3/binverdict/run.py --only perf --rounds 9 --sizes 10000,1000000
```

`LAIR_COPY` is a folder holding `src/backend/engine-locate.ts` at the pinned commit, for machines without the Lair repository. Omit `--lair-copy` to read the pinned file with `git show` from `/Users/spica4345/Projects/lair`. The runner writes generated files under `work/`. `--seed` selects the random seed and `--random` controls the random cases per entry in addition to boundary fixtures. Case comparisons use rs/rust and rs/llvm. Mutation runs establish the rs/rust baseline, then apply eight single-site source edits. The smoke timings record median nanoseconds and allocation counts for each round in both lanes. Sizes select the classification and step call count (M) and the long extension input length (L).

## Host boundary

The caller owns `realPathWithoutTraversal`, `isFile`, `lstatSync`, `isScript`, `canRun`, `isAcpEngine`, `pushLocateResult`, `hostStyle`, `packageJson`, `launcherNatives`, `npm.natives`, `resolve`, `dirname`, and error object construction. The Node fakes use identity `resolve` and distinguish the file flag for a supplied path from the file flag for its nonempty real path. The harness compares the ordered pushed path/result pairs and the returned result, binary, and npm root. Standalone classifications also compare the optional real path.

## Step 0

| Source representation | Port representation |
|---|---|
| Result string union | `i64` codes 0 missing, 1 not-exe, 2 broken-link, 3 shim, 4 no-exec, 5 found, 6 found-as-given. Codes 4 and 5 carry the resolved path at the host boundary. Code 6 uses the supplied native path and is logged as found. |
| Regex tests and extension strings | Byte loops and borrowed UTF-8, with ASCII folding on the case-insensitive paths |
| Filesystem calls | Host flags and resolved path strings |
| Multi-step search | `Step { action, index, code }`; the host supplies a list count, root presence, or verdict for the next stage |
| Error objects | `Attempt { ok, retry, error_code }`; 0 success, 1 WireError, 2 Error |

## Structure

| Entry | Hand Rust | Pruv |
|---|---|---|
| `extname_span` | Borrowed byte slice, reverse `usize` scan with dot and component state | Same walk via `str_bytes`; byte access uses `u8` and `usize` |
| `classify`, `native_verdict` | Borrowed strings, flags, bounded ASCII suffix walk | Same calls, types, and branches |
| `choice_attempt` | Three booleans in, scalar record out | Same |
| `chosen_step` | Scalar stage dispatch with extension and suffix helpers | Same |
| Allocations | None in the entries | No allocation operations in the source |

## Intent, bug, and accident

- Windows classification admits runnable, non-script executable paths. A command suffix or an executable treated as a script yields a shim. POSIX uses the run flag, including for scripts.
- The two ACP JavaScript checks differ in case sensitivity in the pinned source. The native check is case-sensitive and returns the path as supplied. The chosen-path check folds ASCII and prefers the real path when present.
- Launcher results precede npm results. If every fallback misses, the result is the original candidate verdict. npm success alone adds the npm root.
- Extension scanning ignores trailing separators, while regex matching uses the original full path. For example, `a.exe/` has an executable extension and `a.cmd/` misses the command-suffix test. These are preserved edge behaviors. The measured hand comparison found no divergence from the pinned source.

## Known differences

| Topic | Comparison |
|---|---|
| ASCII lowercase vs JS toLowerCase() | Node 26.4.0 swept U+0080 through U+10FFFF. Zero non-ASCII characters lowercased to a nonempty substring of `.exe`, so the ASCII comparison produces the same `.exe` decision. |
| UTF-8 bytes vs JS string offsets | The span indexes UTF-8 bytes. The judge converts Node's extension and trimmed path to byte lengths. Inputs are valid UTF-8 strings. |

## Contracts and gaps

`extname_span` states span bounds, a leading dot for a nonempty span, and the exact span for `a.`. A complete characterization of the component and dot rules is left to the Node comparison. Suffix predicates describe ASCII matching without calling the executable walks. Classification contracts pin the host-only branches and short Windows inputs. The other Windows results depend on the extension scan. The staged contract pins the host-driven branches and limits the actions for the extension-dependent Windows not-exe branch.

## Measured (PC Linux)

- Cases: Node, hand Rust, Pruv rs/rust and rs/llvm gave 0 differences on 19,440 cases for each of seeds 1 and 2. Pruv verification passed.
- Mutants (rs/rust): all eight die. Six are rejected by verification (`native_fold`, `chosen_case_sensitive`, `first_verdict`, `npm_before_launcher`, `dotfile`, `no_link`); `win_separator` (415 differences) and `exe_case_sensitive` (139) are caught by the case comparison.
- Entries allocate nothing in any measured round.

Perf smoke, PC Linux, not a counted measurement. Median of 9 rounds in ms, two runs; ratios are Pruv / hand.

| Cell | rs/rust hand, Pruv | ratio | rs/llvm hand, Pruv | ratio |
|---|---|---|---|---|
| `classify` M (10,000 calls) | 0.100/0.099, 0.089/0.091 | 0.89, 0.91 | 0.099/0.101, 0.096/0.097 | 0.97, 0.96 |
| `chosen_step` tiny (10,000 calls) | 0.065/0.073, 0.0084/0.0086 | 0.13, 0.12 | 0.061/0.066, 0.0094/0.0100 | 0.16, 0.15 |
| `extname_span` L (1,000,000 bytes) | 1.28/1.30, 1.11/1.08 | 0.86, 0.83 | 1.30/1.32, 1.06/1.09 | 0.81, 0.82 |

No cell is above 1.0x. The `chosen_step` tiny gap in Pruv's favor reproduced, but its cause was not investigated (the arguments are mostly constants, so the lanes may differ in inlining). Do not read it as a speed result.
