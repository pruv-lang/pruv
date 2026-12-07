# Registry view and prune judgements

LMAP-TP. Lair `6abd85a4d`, `src/remote/registry.ts` (constants from `src/remote/shared.ts`). `hand/regview.rs` and `root.pruv` judge:
the invite state (`inviteState`), the person view (`personView`: owned live devices, newest last-seen, `run` flags, `subjectTail`),
the registry prune (`pruneInvites`: which devices / invites / people survive), the disk version (`serializeRegistry`), the audit actor
kind (`deviceActor`), the audit outbox limit (`addAudit`), the pairing-code alphabet pick (`randomCode`), the optional device fields
(`deviceView`) and the V1 spent-list move (`migrateV1`).

The host reads the registry, calls `Date.now()` and `randomBytes`, builds the output objects, and writes files. A judgement returns
indices into its input Vecs (the host copies the kept records), a flag set, or an enum. `Date.parse` is the `ms_from_iso` library
(`bench/l3/lib/isotime.pruv`) plus a local wrapper for the `.d` / `.dd` fraction forms (22 / 23 bytes), which the library does not take.

Inputs are the texts the registry validates on load (`ISO_TIME`, ASCII): other `Date.parse` forms such as `12/08/2026` are out of
the judged domain (the host rejects them before these functions run; the TQ port checks them). Positions are `usize`, kinds are enums.
`tail_units` counts UTF-16 units like `String.prototype.slice(-8)`; a cut inside a surrogate pair gives U+FFFD in the UTF-8 text (KD-TP1).
`person_view` returns the index of the newest device (the first one on a tie); Lair returns the equal text. `disk_version`
takes `any_identity` only with at least one person (an identity lives on a person).

## Run

Run from this directory in the full Pruv worktree. The default compiler is `pruvc-rs/target/release/pruvc`; `PRUVC_RS`, `RUSTC`,
`CLANG` and `LAIR_REPO` override the environment. The judge needs a Node with `stripTypeScriptTypes` and `String.prototype.isWellFormed`.
`--lair-copy DIR` names a directory that holds `src/remote/registry.ts` and `src/remote/shared.ts` of the pinned commit (the judge
checks their hashes); without it the judge reads them with `git -C $LAIR_REPO show 6abd85a4d:...`.

```sh
python3 run.py --only cases
python3 run.py --only mutants
python3 run.py --only structure
python3 run.py --only perf --rounds 9
```

`work/` receives the generated Rust / LLVM, the harness binaries and the smoke numbers (median of alternating hand / Pruv rounds with
allocation count and peak heap).
