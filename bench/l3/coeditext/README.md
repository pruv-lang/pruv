# LMAP-KH — coeditext

Pure text operations from Lair `src/backend/coedit.ts` at **8bd72631**. The Node judge asserts each copied source line against the snapshot before evaluating the extracted expressions and method body.

| Piece | Lair lines | Port |
| --- | --- | --- |
| Decode checks | 36, 39–41 | Scan the first 8,000 bytes for NUL. Classify CRLF, bare LF, and lone CR in valid UTF-8. |
| Normalize | 43 | Reserve one string and copy runs, mapping CRLF and lone CR to LF. |
| Page window and continuation | 25, 393–400, 404 | Compute the 24,000-unit window stop from aligned byte and UTF-16 offsets. Take the actual fitted end and total separately for the continuation decision. |
| Replacement | 531–541 | Return the change flag and UTF-16 and UTF-8 byte ranges for old and inserted text. |

Fatal UTF-8 decoding is host-side. Lair's `TextDecoder` also drops a leading BOM. The other host responsibilities are aligning offsets, computing the fitted end and total, redaction, constructing ChangeSet and page objects, and file IO. Input strings are valid UTF-8 and page offsets designate the same scalar boundary in both coordinate systems.

The replacement scans matching UTF-8 bytes in both directions. It rounds the prefix back to a scalar boundary and accounts for any matching high surrogate when the suffix reaches that prefix. The matching high surrogate was counted against Lair's suffix budget before the prefix was rounded back. A partial low-surrogate match is discarded by advancing the suffix endpoints to the next scalar boundary. Counting the retained prefix and the unmatched middle yields UTF-16 offsets.

From the repository root, using Node, Python 3, rustc, a built pruvc-rs, and LLVM tooling:

```sh
python3 bench/l3/coeditext/run.py --lair-copy <dir>
python3 bench/l3/coeditext/run.py --lair-copy <dir> --only perf
```

`<dir>` holds `src/backend/coedit.ts` as of 8bd72631. Without `--lair-copy` the judge reads it with `git show` from `$LAIR_REPO` (default `~/Projects/lair`). The PC lane script does not copy `work/`, so place `<dir>` outside it there.

Use the Linux benchmark lane for smoke measurements. The smoke cells are the 1 MiB replacement with a middle edit, CRLF normalization, and mixed-ending detection. The Node comparison covers exact offsets, including overlapping emoji cases, and checks that applying the returned edit reconstructs the new text.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 4.3-5.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | replacement L | 0.840 (0.830-0.850) | at or under hand |
| rs/rust | normalize_eol L | 1.150 (1.120-1.180) | over hand in every run |
| rs/rust | mixed_endings L | 0.980 (0.960-0.990) | at or under hand |
| rs/llvm | replacement L | 0.840 (0.830-0.870) | at or under hand |
| rs/llvm | normalize_eol L | 1.050 (1.040-1.050) | over hand in every run |
| rs/llvm | mixed_endings L | 1.060 (1.060-1.080) | over hand in every run |
