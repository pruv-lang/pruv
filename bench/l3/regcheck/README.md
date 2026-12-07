# Registry record validation

LMAP-TQ. Lair `6abd85a4d`, `src/remote/registry.ts` (check part; constants from `src/remote/shared.ts`). `hand/regcheck.rs` and
`root.pruv` decide whether a parsed registry record is valid: ISO times, UUIDs, hex hashes, texts and ids, devices, people (with their
access rows), invites, the reissue record, the spent list, audit events, and the cross-record rules (duplicate ids, orphan devices,
disk version, identity uniqueness). A check returns `Option<Bad>`; the host keeps `JSON.parse` and maps each `Bad` variant to the
Lair message.

Parsed JSON values enter as `JVal` enums. Nested lists (access rows, audit targets / details) are flat Vecs with an owner index.
JS `trim()` whitespace is reproduced exactly. Category names that are `Object.prototype` keys (Lair throws) and lone surrogates are
outside the judged range.

## Run

Run from this directory in the full Pruv worktree. `PRUVC_RS`, `RUSTC`, `CLANG` and `LAIR_REPO` override the environment. The judge
needs a Node with `stripTypeScriptTypes` and `String.prototype.isWellFormed`. `--lair-copy DIR` names a directory with the pinned
`src/remote/registry.ts` and `src/remote/shared.ts` (hashes are checked); otherwise they come from `git -C $LAIR_REPO show 6abd85a4d:...`.

```sh
python3 run.py --only cases --lair-copy DIR
python3 run.py --only mutants --lair-copy DIR
python3 run.py --only structure
python3 run.py --only perf --rounds 9 --lair-copy DIR
```

`work/` receives generated Rust / LLVM, harness binaries and the smoke numbers (median of alternating hand / Pruv rounds, with
allocation count and peak heap).
