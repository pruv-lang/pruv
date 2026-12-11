# Participant projection

LMAP-AEV ports `participantProjectionOf` from Lair `fc7754176`,
`src/backend/participant-projection.ts:6–11`, and the identifier predicate
from `src/backend/requests/common.ts:71`. The decision borrows a position-
matched kind slice and candidate string vector. It applies the root guard,
the array guard and the ASCII identifier grammar, preserving order, case
and duplicates. Person text is copied unchanged when the original value
was a nonempty string. An object or array run is passed through via its
opaque identity handle.

The adapter supplies plain wire observations. Kind tags are absent (0),
null (1), string (2), object (3), array (4), boolean (5) and number (6).
Nonstring elements retain their own tags and get an unused candidate
string. The judge verifies the full source hashes before extracting its
oracle. It checks own-field presence, includes a distinct object with
equal contents in the handle table, and resolves only the returned handle
for the identity comparison. The original projection's project array
must be fresh and the inputs must be unchanged. Native lanes accept Unicode
scalar text. Unpaired-surrogate observations are counted separately.
Run objects may contain any plain wire data because their content remains
opaque to the decision.

With Node supporting `stripTypeScriptTypes`, a proof-capable release Pruv
compiler, rustc and Clang, run from the repository root:

```sh
python3 bench/l3/participantproj/run.py --lair-copy /path/to/lair-copy
python3 bench/l3/participantproj/run.py --only structure
python3 bench/l3/participantproj/run.py --only perf --lair-copy /path/to/lair-copy
```

The copy must retain the original `src/` paths. Alternatively, `LAIR_REPO`
selects a Git checkout with the pinned commit. `PRUVC_RS`, `RUSTC`,
`CLANG` and `NODE` select executable paths. `--seed` and `--random` change
the corpus. `--hand-only` runs the independent Rust lane.
The performance lane requires Linux with GNU time and at least five
alternating rounds. It reports median time and allocation events per call,
peak live heap above the prepared-input baseline, and process max RSS.
