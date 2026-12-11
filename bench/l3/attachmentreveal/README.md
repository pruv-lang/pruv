# LMAP-ALF · Attachment reveal

| Entry | Hand Rust and Pruv shape |
|---|---|
| `displacement` | Six by-value binary64 measurements and a binary64 result. Test right clipping, then measured width, then left clipping. Keep the selected subtraction and the positive-zero fallback. |
| `should_scroll` | One by-value binary64 argument and a bool result. Take the absolute value and test the strict threshold. |

There is no traversal, aggregate copying, or allocation. The host owns the snapshots, pinned-item choice, frame scheduling, and reads and writes of the scroll property. An oversized item aligns its right edge even when that requires a negative displacement. A quiet frame does not access the scroll property. SPEC R-6z1-12 supports exact result bits for numbers and classification for NaNs.

Run `python3 bench/l3/attachmentreveal/run.py --inspect` with the release compiler or set `PRUVC_RS`. The judge checks the full `src/renderer/composer.ts` SHA-256 at Lair `a72d4253d93aaa32c1b320870041bf4ed9f6e91c` in Git mode (`LAIR_REPO`) or `--lair-copy` mode. The default seed is 30902. The pinned reveal and pin selection run against virtual elements and queued frames. The judge compares scroll traces and complete predicate results before replay. After the structural comparison, `--bench 5` enables alternating smoke runs on prepared geometry.
