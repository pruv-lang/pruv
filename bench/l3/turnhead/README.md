# Phone turn head projection (turnhead)

Status: LMAP-XG. 3280 cases (280 fixed + 3000 random), 0 unexplained differences on rs/rust and rs/llvm; 45/45 mutants killed. Smoke perf only (rs/rust / rs/llvm): turn_head_S 1.07x / 1.25x, turn_head_M 1.14x / 1.12x, turn_head_L 1.03x / 0.98x, turn_more_M 1.29x / 1.18x (GAPS LMAPXG-P1..P7, M1). Notes: `work/lmapxg/NOTES.md` (not in git).

Pinned Lair commit `dc75b4738`, file `src/remote/phone-shapes.ts`, function `turnOf`: lines 1032-1049 (id through `report`) and 1069-1072 (`nativeAgents`, `continuation`, `startChoice`, `chatRefs`), with `ROW_STATUS` (64-67). The judge checks sha256 sums and runs the exact lines as Lair (types stripped with `stripTypeScriptTypes`).

| Port | Source |
| --- | --- |
| `turn_head_of(h: ref Head) -> String` | 1033-1049: the JSON text of the object, keys in the TS write order |
| `turn_more_of(h: ref Head) -> String` | 1069-1072 added to an empty object (`{}` when nothing is set) |
| `ROW_STATUS` | exhaustive match over `TStatus` |

Copied read-only: `bench/l3/phonesteer/root.pruv` 11-43, 53-884, 928-1099 (text helpers, `scrub`, JSON writer, `put_i18n`, attachment / steer / activity writers); `bench/l3/phonemore/root.pruv` 13-22, 135-143, 159-224, 245-305 (agent and chat-ref writers). The hand Rust copies the matching hand pieces.

Host (not ported): `displayText(turnDisplay(turn, STREAMING.has(status)))` (the host passes `reply`), `asyncReplyDisplay` (`prompt_display` and each steer's `display`), the `costUsd` number (passed as its `JSON.stringify` text, so no f64 in the root; GAPFIX14C7 G4 / G5), loading the `Turn`, and joining the segment objects of `turnOf` (this head, the approval part `turnappr`, this "more" part, the tail) in that order (PLAN-127 host plumbing).

Optional arrays that are written even when empty (`changes`, `resultFiles`, `suggestions`, `report.*`) are a `has_*` flag plus a `Vec` (an `Option` of a record holding `Vec`s is rejected, GAPFIX11-D1).

A steer or activity record with `id` / `text` / `title` / start time over 1e6 bytes writes nothing (outside the judged range).

## Known differences

- KD-TN1: a cut inside a surrogate pair. Lair keeps a lone surrogate; UTF-8 text writes U+FFFD.
- KD-XG1: Lair writes a stored `usage`, `report` or `startChoice` object in its stored key order; the port writes the declared order.

```sh
cd bench/l3/turnhead
python3 run.py --rounds 5
```

Without `--lair-copy` the judge reads the pinned files with `git show dc75b4738:<path>` from `~/Projects/lair` (set `LAIR_REPO` to move it). `--only structure|cases|mutants|perf`; `PRUVC_RS` / `CLANG` select a compiler. Smoke perf cells: `turn_head_S` (no lists, 1e6), `turn_head_M` (5 of each list, 1e5), `turn_head_L` (50 activity, 20 steers, 100 changes, 50 result files, 1e4), `turn_more_M` (5 agents, 5 chat refs, start choice, 1e5).
