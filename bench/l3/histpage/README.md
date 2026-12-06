# History paging

This port covers text page offsets, delegation part codes, activity entry formatting and
windowing, queue kind and flags, and queue text clipping from Lair commit `8bd72631`.
The host resolves `target ?? tool`, selects text by part code, validates offsets, applies
redaction, fits the JSON budget, and assembles records. Queue text and held/stuck reasons
use 200 units, and the waiting title uses 120. The flags use bits 0–5 for truncation,
attachments, delivery, mode, held reason, and stuck reason, with the waiting kind above them.

From the repository root, with Node, Rust and Clang available, run
`python3 bench/l3/histpage/run.py --lair-copy bench/l3/histpage/lair-copy --smoke`, where the
`--lair-copy` folder holds the two pinned Lair sources (`src/backend/requests/history.ts` and
`ai-result.ts`, not committed).
Set `PRUVC_RS` to a prebuilt compiler when needed. `--seed` and `--random` control the
generated cases. The three smoke cells have no performance gate.

Positions and budgets count UTF-16 units. `alignOffset` and `clipChars` are rewritten over
UTF-8 bytes. Text passes between entries as `str` and owned results as `String`.

| Row | Behavior or limitation |
| --- | --- |
| KD-1 | The window drops a lone surrogate half at either edge and increments `from` when it drops the leading half. The judge compares both the narrowed window and every final page for the tested offsets and budgets. |
| LMAPJU-G1 | Borrowed text entry results are unavailable on rs/llvm. The host selects the borrowed text using the part code. |
| LMAPDT-G1 / LGCF-E1 / LMAPGS-E1 | The window contract cannot pass its owned string field to the `str` counter, and contracts cannot call the counter's loop. The window proves the byte bound and checks the UTF-16 bound in the judge. Exact Unicode clipping and alignment are also judged. |
| LMAPHA-G1 | The verifier lacks per-byte UTF-8 validity facts. The shared span walk guards the final scalar width and checks the selected slice's byte boundaries. |
| LMAPJU-E1 | Exact entry and window contents are checked by the judge. The contracts pin lengths and position facts. |
| LMAPKJ-C1 | Source strings containing preexisting lone UTF-16 surrogates are outside the UTF-8 entry domain. |

The entry formatter's worst-case builder bound and the maximum window budget follow the
Pruv string catalog's 2^40 byte limit. The window adds units with signed saturation for
counts beyond its i64 result range.

## Perf (PC Linux, REMEAS-11, K=5)

Measured 2026-12-06 on main 2437b2e7, perf mode of run.py (15 rounds); WSL 1-min load 2.1-2.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | activity_window L | 1.002 (0.993-1.020) | noise band (over median) |
| rs/rust | entry_text M | 0.860 (0.849-0.866) | at or under hand |
| rs/rust | clip_len M | 1.028 (1.017-1.041) | over hand in every run |
| rs/llvm | activity_window L | 1.072 (1.050-1.076) | over hand in every run |
| rs/llvm | entry_text M | 1.062 (1.030-1.071) | over hand in every run |
| rs/llvm | clip_len M | 1.023 (1.021-1.037) | over hand in every run |
