# attachslots (LMAP-OB)

Pure parts of two Lair files (commit 54e1878a). File copying, promises, the wait queue, `AbortSignal` listeners, `identifier.test`, `isAbsolute`, `uploadedAttachment`,
`appendPendingAttachments`, `WireError` / `wire(...)` texts and `Snapshot` objects stay on the host; the host passes flags / counts and keeps the queue itself.

## Pieces
- `attach/` — `src/backend/attachment-import.ts` (53 lines, `importAttachmentFiles` l28-53): `path_verdict` (l30: `isAbsolute` flag + `path.length <= PATH_MAX` = 8192 UTF-16 units
  counted from UTF-8 bytes in one u8 walk; 4-byte lead = 2 units, continuation = 0), `import_input_verdict` (l29-33: 0 ok, 1 pick refusal, 2 upload id invalid),
  `session_verdict` (l36-39: 0 go on, 1 missing, 2 existing upload), `limit_verdict` (l41: 1 over ATTACHMENTS_PER_REQUEST = 16), `scene_plan` (l48: the file indexes that get a scene).
  The upload id lowercase and stamp (l34, l47) are host actions; the judge asserts the stamp.
- `slots/` — `src/backend/check-slots.ts` (49 lines, `createCheckSlots` l16-49): `slot_enter` (0 take, 1 wait, 2 refuse), `slot_finish` (0 nothing, 1 hand over, 2 free),
  `slot_promote` (waiters started uncounted; host maps string key -> i64), `slot_clear` (waiters stopped). The judge runs the real `createCheckSlots` on scripted
  run / finish / abort / promote / clear traces; the Rust harness is a host model (queue, counted flags, trace) driving the entries (events `s` started, `f` finished, `x` AbortError).
- Constants judged from the pinned lines: `ATTACHMENTS_PER_REQUEST` (src/shared/session-run.ts:7), `PATH_MAX` (src/shared/input-limits.ts:3), `identifier` (src/backend/requests/common.ts:71).
- No already-ported callee is copied (`isAbsolute` and the identifier test are host flags, never both a flag and a port).

Hand Rust walks bytes as `u8` with `usize` indexes, never widened to `i64` (LMAPHE-S1). Entry `requires` are ranges only (no per-element `forall`).

## Run
`python3 bench/l3/attachslots/run.py --lair-copy bench/l3/attachslots/lair-copy [--perf --rounds 3] [--piece attach|slots]`
(Node judge, hand Rust, Pruv rs/rust and rs/llvm, 13 + 9 mutants). `lair-copy/` holds the five pinned TS files; the judge asserts each used line range by SHA-256.
