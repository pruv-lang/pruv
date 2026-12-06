# Git metadata port benchmark

## Step 0 — Redesign

- Replace UTF-16 slicing of a detached HEAD with byte loops over ASCII hex digits.
- Replace regular expressions with byte prefix, suffix, whitespace, and line-terminator checks.
- Represent Option<string> with a flag entry and a bare String entry.
- Pass win32 as an i64 flag.
- Find the basename and parent cut with a backward byte scan for the last separator. Preserve drive and UNC share roots.
- Leave try/catch, lstat, readFile, path.resolve, and the GitInfo object on the host.

The benchmark uses Lair commit 9045eacf, src/backend/migrate/git-info.ts lines 1–71. The hand Rust implementation walks bytes as u8 / usize, never widened to i64 (LMAPHE-S1).

| Piece | Role |
| --- | --- |
| root.pruv, hand/gitinfo.rs | Proof-checked port and hand Rust reference |
| harness.rs | Case replay, UTF-8 hex output, alternating performance samples, and checksums |
| judge.mjs, lair-lines.ts | Line-by-line pinned source check and execution of the original functions in a VM |
| run.py, pruv.json | Case generation, backend builds, mutation checks, and project manifest |

| Entry | Lair lines | Inputs and result |
| --- | --- | --- |
| has_first_line, first_line | 15–20 | Regular-file flag and stat size in bytes. first_line takes file text as its first argument. A readable empty line has flag 1. |
| head_kind, head_branch | 31–39 | Trimmed first line. Kind 0 means absent, 1 means a ref name, and 2 means a detached commit. A detached commit has at least 40 ASCII hex digits and returns the first seven bytes. |
| has_linked_gitdir, linked_gitdir | 24–27 | Trimmed first line. Return the match flag and the trimmed target before host resolution. |
| repo_root | 43–46 | Resolved common path and win32 flag. Drop a final .git directory component. |
| repo_name | 43–46 | Root and win32 flag. Take the final component and remove one case-sensitive .git suffix. |
| repo_key | 43–46 | Resolved common path and win32 flag. Lowercase ASCII on win32 and preserve the input on POSIX. |
| verdict | 52–66 | Stat kind 0 missing, 1 directory, 2 file, or 3 other, plus a linked-target flag. Return 0 absent, 1 direct, or 2 linked. |

The host supplies valid UTF-8, absolute normalized repository paths, and trimmed first-line text for the HEAD and gitdir entries. The VM delegates basename and dirname to Node's POSIX or win32 implementations. It preserves the supplied absolute spelling at the repository resolve boundary to exercise both Windows separator spellings. A POSIX backslash is a filename byte. The linked-target judge captures the argument passed to resolve. The verdict judge runs readGitInfo through the commondir lookup using in-memory stat and file data.

The whitespace set is ASCII tab through carriage return (0x09–0x0D) and space (0x20). The first line ends at the first LF. Trimming also removes a preceding CR. Internal CR, LF, U+2028 and U+2029 are excluded from the gitdir regex payload. The spec judge asserts that each tagged fixture diverges from the pinned source, then supplies the port expectation.

| Known difference | Behavior | Spec judge |
| --- | --- | --- |
| KD-1 | JS trim removes Unicode whitespace including NBSP, BOM, and em space. The port leaves those bytes in the first line or ref body. | ASCII trim and the ref-prefix rule |
| KD-2 | JS gitdir matching consumes Unicode whitespace after the colon, including leading U+2028. The port preserves NBSP and rejects the payload starting with U+2028. | ASCII trim plus JavaScript dot exclusions |
| KD-3 | JS win32 toLowerCase can lowercase or expand non-ASCII text. The port lowercases ASCII and preserves non-ASCII bytes. | ASCII-only case conversion |

## Run

Use Rust and Node with node:module.stripTypeScriptTypes. The LLVM backend also uses Clang.

~~~sh
python3 bench/l3/gitinfo/run.py --lair-copy /path/to/pinned-copy --hand-only
python3 bench/l3/gitinfo/run.py --lair-copy /path/to/pinned-copy --backend both
python3 bench/l3/gitinfo/run.py --only perf --backend rs/llvm --rounds 5
~~~

The pinned copy holds the original file at src/backend/migrate/git-info.ts. The default copy location is _lair under this directory. Select rs/rust (rust), rs/llvm (llvm), or both with --backend. Choose cases, mutants, or perf with --only. Set --seed and --random for reproducible randomized inputs and --rounds for performance samples. Set --pruvc or PRUVC_RS if the compiler is outside pruvc-rs/target/release/pruvc.

The case protocol encodes strings as x followed by UTF-8 hex bytes, with x alone for the empty string. Flags and integer codes use decimal. The runner fails on unexplained differences or surviving mutants. Mutations exercise the size boundary, detached HEAD threshold, gitdir prefix, suffix removal, and Windows separators.

The performance cells report median ns/call and Pruv/hand ratios for head_branch M (100,000 generated HEAD lines) and repo_name L (long POSIX and Windows paths).
