# LMAP-I screen: capture frame decision and web history entry read from Lair

Two decisions ported from the Lair source at commit **657ef63e** (`/Users/spica4345/Projects/lair`, read only, with
`git show`). The hand Rust (`hand/screen.rs`) was written first. The Pruv port (`root.pruv`) has the same structure,
and Node only judges the output. Ints, bools, payload-free enums and one `Option` record: no text leaves a read (no
LG-11), and there is no Electron, DOM or IO.

| Lair source (657ef63e) | Port | What it decides |
|---|---|---|
| `src/screen/capture.ts:238-258` (onDoor) | `door_keyframe`, `door_credit` | a keyframe request replaces credits (floored at 0), forces a key, may ask for a config, and resets the input-time order on a new generation; negative credit grants add nothing |
| `src/screen/capture.ts:496-545` (onFrame gate) | `frame_step` -> `FrameAction` | drop a frame (no slot / flushing / queue > 2 / non-increasing timestamp) or encode it as a delta or a keyframe (forced, or 2 s since the last key, 10 s within 5 s of starvation) |
| `src/screen/capture.ts:349-371` (onEncoded tail) | `chunk_step` -> `ChunkAction` | drop a stale chunk, a delta while waiting for a key, a chunk with no credit (force a key), or a non-key / no-config chunk while a config is owed; otherwise send it and spend one credit |
| `src/screen/capture.ts:172-183, 370-371` | `chunk_posted` | a sent keyframe ends the key wait; an unsent keyframe forces the next one |
| `src/web/session-history.ts:11-14` (navOf) | `nav_of` -> `Option<Nav>` | the history entry read: an entry only when `lairNav` is truthy, its epoch is text and `i` is a finite number |
| `src/web/session-history.ts:34-51` (onPopState) | `pop_target`, `pop_after` -> `PopAction` | seek only to an entry of this document; restamp when the cursor did not land; skip one more entry back/forward when nothing was applied, inside base/end |
| `src/web/session-history.ts:53-57` (seek driver) | `seek_delta` | the `history.go` distance (0 = no call) |

Boundary decoding (done by the caller or the harness, not ported):
- `performance.now()` and `frame.timestamp` are taken as integer ms / us. `lastInputTs = -Infinity` is `has_input = false`
  and `lastStarved = -Infinity` is `starved = false`.
- The chunk's `tag && tag.gen === gen && tag.epoch === epoch && port && gen !== 0` is one `live` bool.
- `history.state` becomes `(has_nav, epoch_is_text, epoch id, i_is_finite, i)`. Equal epoch texts get equal ids, so
  no text crosses. `i` is read only as an i64 integer (-0 is 0).

Not in scope (other capture.ts paths): no-output/sustain/recovery timers, the `starvedSince` post, the bad-timestamp
encoder restart, the `lastInputTs` rollback on encode failure, `keyWaitTs` and `tryRecoverStall`.

## Run

```
python3 bench/l3/screen/run.py --only cases     # generated cases, Node judge, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/screen/run.py --only mutants   # 10 string mutants of root.pruv (rs/rust)
python3 bench/l3/screen/run.py --only perf      # M/L cell (n = 1e4, 1e6) vs hand, 9 rounds
```

`cases` and `mutants` need Node 26 (it imports the .ts directly) and the Lair checkout, so they run on the Mac. `perf`
does not need Lair, so it runs on the PC Linux lane (`work/gate/linuxrun.sh`). `judge.mjs` runs
`web/session-history.ts` as written: only its import line is swapped for stubs of `renderer/session-history`, and
window/history/location are fakes. `screen/capture.ts` is a DOM/WebCodecs window body with module state, so its
decision lines are transcribed in the judge with line citations and TS number semantics (-Infinity, `!(ts > last)`).
Outputs go to `work/` (ignored).

## TS behaviour sorted

| Behaviour | Sort | Port |
|---|---|---|
| credits gate `credits - tags <= 0`, queue limit 2, flush hold, strictly increasing timestamps | intent | same |
| keyframe every 2 s, 10 s while starved within the last 5 s | intent | same |
| a NoSlot frame marks starvation only when `gen !== 0` (no generation = not streaming yet) | intent | same |
| a new generation resets the timestamp order; the same generation keeps it | intent | same |
| `Math.max(0, credits)` on a keyframe door, negative credit grants ignored | intent | same |
| a delta dropped while waiting for a key is counted in `droppedDeltas`; a no-credit drop forces a key | intent | same |
| config owed: only a keyframe with a decoder config can carry it; anything else forces a key and waits | intent | same |
| popstate on an entry from another document (or not an entry) restamps the current entry | intent | same |
| skip one more entry when seekTo applied nothing, only strictly inside base/end | intent | same |
| `typeof i === 'number' && isFinite(i)` admits fractional or huge `i`, which Lair never writes | accident | KD-1 |
| none found | bug | - |

Known difference (judged by the spec judge):
- KD-1: a `lairNav.i` that is finite but not an i64 integer (1.5, 1e20). TS seeks to it and then restamps (the cursor
  can never equal it). The port reads no entry and restamps without a seek. Spec judge: `seek=none restamp`. 39 cases.

## Structure table (hand Rust vs Pruv Rust output): 0 differences

| Function | Types / ownership | Branches | Allocation / copies |
|---|---|---|---|
| `door_keyframe` | `&mut Capture` (11-field Copy struct), unit | gen check, value `if` floor, config flag | none |
| `door_credit` | `&mut Capture`, unit | `n > 0` | none |
| `frame_step` | `&mut Capture` -> `FrameAction` (6 variants) | slot gate (+ starved mark), flush, queue, ts, value `if` interval, key | none |
| `chunk_step` | `&mut Capture` -> `ChunkAction` (6 variants) | live, key wait, credit, config (nested) | none |
| `chunk_posted` | `&mut Capture`, unit | sent / else-if key | none |
| `nav_of` | ints/bools -> `Option<Nav>` (2-field Copy struct) | one `if` | none |
| `pop_target` | `Option<Nav>` by value -> `Option<i64>` | guarded `match` | none |
| `pop_after` | ints -> `PopAction` (4 variants) | cursor, applied, back / else-if forward | none |
| `seek_delta` | `i64, i64 -> i64` | none | none |

The Pruv Rust output adds only the entry wrapper that checks `requires` at run time (i128 copies) before the body.
On rs/llvm the inout record is `pruv_elements::Capture` (repr(C)), not `sol::Capture`, so the harness takes the type
per back end (`@SOLCAP@`).

## Results (seed 1)

- Cases: 6424 (capture sessions 3390, popstate 2726, seek driver 308). 0 unexplained differences on rs/rust and
  rs/llvm, hand and Pruv. KD-1 covers 39 cases. Every action of every enum appears in the judged output.
- Mutants: 10/10 killed. All 10 were rejected by verify (`ensures`).
- Perf (PC Linux lane, median of 9 rounds, ratio = Pruv / hand, 0 allocs on both):

| Back end | Cell | n = 1e4 | n = 1e6 |
|---|---|---|---|
| rs/rust | capture | 1.099 | 1.030 |
| rs/rust | history | 1.053 | 1.028 |
| rs/llvm | capture | 2.857 | 1.757 |
| rs/llvm | history | 4.618 | 1.392 |

rs/llvm is open: there is no cross-object inlining (LG-4).
