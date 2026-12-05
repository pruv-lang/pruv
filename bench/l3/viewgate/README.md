# ViewGate

An allocation-free port of the pure decisions in Lair commit `8bd72631` from
`src/renderer/view-only.ts` and `src/renderer/host-features.ts`. The
`host-admin` constant comes from `src/remote/shared.ts:255`.

- `hand/viewgate.rs` and `root.pruv` use the same short-circuit decisions
  and indexed search. The search returns the vector length on a miss.
- `pruv.json` selects the Pruv root. `harness.rs` drives both ports with
  identical inputs and times prepared inputs outside parsing and setup.
- `judge.mjs` checks the pinned source lines and executes the corresponding
  function bodies with injected state and inert refresh hooks. `run.py`
  builds and checks both backends and reports contract- or oracle-killed mutants.

Run from this folder:

```sh
python3 run.py
python3 run.py --lair-copy /path/to/pinned-files
python3 run.py --only perf --bench 3
```

The copy must preserve the three source paths above. By default the runner
reads the pinned files from `~/Projects/lair` or `LAIR_REPO`. Set
`PRUVC_RS` to reuse a compiler build and `CLANG` to select a Clang matching
the emitted LLVM IR. Otherwise the runner builds the compiler with Cargo
offline. `--backend rust` or `--backend llvm` selects one backend. The
perf-only command runs without Lair or Node. It uses last-hit searches of 128
(M) or 4096 (L) items and a scalar revoked-reason case.

Permission codes are 0 (null or empty), 1 (full), and 2 (other). Phase codes
are 0 to 5 in connecting, connected, reconnecting, revoked, version-mismatch,
failed order. Reason code 0 means open. The pairs 1/2, 3/4, 5/6 and 7/8 are
revoked, checking, disconnected and view-only, with the odd code for text
input. Roles are 0 (none), 1 (editor), and 2 (viewer). Project IDs and roles,
and folder paths and project IDs, are parallel vectors. The host represents
an absent participant with an empty access list and a missing feature list
with an empty vector plus a separate presence flag for `host_features_known`.

The port handles Rust UTF-8 strings, which preserve equality for the
well-formed Unicode strings in scope. Lair can also represent lone UTF-16
surrogates. Reason keys become numeric codes and an absent project ID becomes
an empty string. Window, IPC, listeners, refresh, wire, accept and translation
are outside the port.

`first_index` proves that the scanned prefix contains no match. It returns
an index because a borrowed vector element cannot be returned as a view
(LMAPGI-G1). The role contract explicitly proves when the first match is an
editor, which lets the caller prove its edit gate without inferring an
existential witness from the other postconditions. The LLVM host binding
takes a `PruvOwned<i64>` for the roles vector. The harness prepares this
buffer before timing.
