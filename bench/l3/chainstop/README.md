# Event chain stop

Port of the pure judgements in `src/backend/automation/event-ingest.ts` at Lair `417befa1`. Hand Rust is `hand/chainstop.rs`, Pruv is `root.pruv`. The Node judge (`judge.mjs`) runs the exact Lair lines (key lines asserted, types stripped) with fake deps, so every entry is judged against the real `push` / `stopped` / `settleTo` / `isSecret` code. Both back ends (rs/rust, rs/llvm) are compared with hand Rust and the judge.

## Entries

| Entry | Meaning (Lair lines) |
|---|---|
| `title_max`, `excerpt_max` | 300 and 8000 UTF-16 units (14, 13). |
| `next_depth` | `cause ? (cause.depth ?? 0) + 1 : 0` (96). |
| `root_pick` | `cause ? cause.rootId ?? cause.id : id` (97): 0 own id, 1 `cause.rootId`, 2 `cause.id`. |
| `chain_limit` | The stop ladder (102-104): 0 none, 1 depth, 2 root (only with a cause), 3 hour; each count is compared as `count + 1 > max`, in that order. |
| `limit_value` | The shown limit value (84) for code 1 depth, 2 root, 3 hour. |
| `cut_units` | `text.slice(0, N)` (121): the UTF-8 byte offset of the cut, counting UTF-16 units from the bytes. |
| `is_secret` | `/^[0-9a-f]{64}$/` (43). |
| `webhook_precheck` | `isSecret(stored) && given.length === stored.length` (200), the length test on bytes. |
| `secret_lines` | Smoke entry: how many `\n`-separated candidates are secrets. |

The host keeps the table counts (`rootEventCount`, `eventCountSince`, read lazily), the hour cut-off time, `sha256`, `timingSafeEqual`, `Date`, the `stopped()` audit write, timers and async delivery, `TASK_CHAIN_DEFAULTS`, the empty-title test and `excerpt ?? ''`.

## Proved and judged

Pruv contracts pin the exact result of every constant and ladder entry (each result code has an iff ensures, boundaries `+ 1 >` on both sides), the lineage rules, the limit pick and the secret byte class and length. `cut_units` proves the offset is in range, that `2 * len(text) <= max_units` returns `len(text)`, and a lower bound on the cut; that it never cuts inside a code point and that `len(text) <= max_units` returns `len(text)` rely on valid UTF-8, which a `str` parameter does not give as a fact (LMAPHA-G1), so they are judged by Node cases only. `secret_lines` is bounded only; its exact count is judged by Node (contract gap LMAPKF-C1).

Known difference (KD): a UTF-16 cut inside a surrogate pair leaves a lone high surrogate in TS; the port stops before the code point. The judge drops that lone surrogate before comparing and prints the number of such rows on stderr (`kd rows`).

Positions are `u8` / `usize` in hand Rust and `i64` in Pruv (LMAPKO-G1 / LMAPLA-G1); tiny calls see LMAPJE-P1 / LMAPKR-P1.

## Running

Pass a folder that holds the pinned `src/backend/automation/event-ingest.ts` and `src/shared/task-actions.ts` (untracked `.lair-copy`, deleted afterwards).

```sh
python3 run.py --lair-copy .lair-copy
python3 run.py --only structure
python3 run.py --only hand --lair-copy .lair-copy
python3 run.py --only cases --lair-copy .lair-copy --backend llvm
python3 run.py --only mutants --lair-copy .lair-copy
CHAINSTOP_PC_LINUX=1 python3 run.py --only perf --rounds 5 --reps 10
```

Structure check: function names in order and `while` count equal between hand and Pruv. Fourteen mutants (threshold, `+ 1`, order, cause flag, defaults, widths, byte class, lengths, counts) must all be killed by a proof failure or by a judge difference. Perf smoke cells: `cut_units_L` (64 KiB mixed text), `secret_lines_L` (20,000 candidate lines), `chain_limit_tiny`; hand and Pruv alternate per round; the label is `smoke, PC Linux` with `CHAINSTOP_PC_LINUX=1`, else `smoke, loaded`.
