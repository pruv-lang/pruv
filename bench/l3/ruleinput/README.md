# ruleinput (LMAP-OA)

Pure parts of two Lair files (commit 54e1878a). File IO, `realpath` / `lstat`, `within`, `sensitivePath`, `isAbsolute`, `access(W_OK)`,
the version check, `WireError` / `wire(...)` texts and the Node `Buffer.concat` stay on the host; the host passes flags.

## Pieces
- `rule/` — `src/backend/candidate-rule.ts` (58 lines): `rule_line` (`- ${text}`), `rule_append_text` (l47-51: the bytes appended after the old
  file bytes = gap + line + eol; CRLF is a u8 byte loop, LMAPHS-G1), `rule_scan_pick` (l31-36, NAMES scan over exists / problem flag arrays:
  -1 none, i the file, -2 - i a read problem), `rule_write_verdict` (l45-52: 0 ok, 1 outside, 2 not writable, 3 stale).
- `folder/` — `src/backend/folder-requests.ts` (43 lines): `list_input_verdict` (l19-24: 0 ok, 1 closing, 2 root, 3 path, 4 search name),
  `locate_verdict` (l32-39: 0 ok, 1 closing, 2 value, 3 sensitive, 4 link, 5 not a file), `inside_verdict` (l27 / l41: 1 inside, 0 outside).
  UTF-16 `length` caps (32768, SEARCH_NAME_MAX = 200 from inputs/common.ts:45) are counted from UTF-8 bytes in one walk (4-byte lead = 2 units,
  continuation = 0, early exit past the cap; chunks "Unit choice"). Lone surrogates cannot be UTF-8: the host decides (LMAPKJ-C1).
- No already-ported callee is copied: `within`, `isAbsolute` and the sensitive-path judgement are host flags (never both a port and a flag).

Hand Rust walks bytes as `u8` with `usize` indexes, never widened to `i64` (LMAPHE-S1). Entry `requires` are the length range only.

## Run
`python3 bench/l3/ruleinput/run.py --lair-copy bench/l3/ruleinput/lair-copy [--perf --rounds 3] [--piece rule|folder]`
(Node judge, hand Rust, Pruv rs/rust and rs/llvm, 8 + 11 mutants). The judge runs the Lair lines themselves (SHA-256 per range) against fakes;
`lair-copy/` holds the two pinned TS files. Flag meaning of `scan_pick` arrays: exactly the two NAMES (the TS has no other length).
