# LMAP-QY agentdl

Splits out of Lair `dc75b4738:src/desktop/browser/agent-downloads.ts` (full hash `dc75b47387aa08588e86098859d61bbf3e1d59a4`): the download limits, request byte summing, the file-count refusal, retiring and dropping request lists, the in-progress test, download state and display lines, and the wait condition. Electron events, file handling, map updates, i18n and time reads stay on the host.

Byte values in hand Rust are `u64` counts. This piece has no raw byte walk; when raw bytes are walked the rule is `u8` with `usize` positions. List positions and file counters are `usize`. The received array is not copied; slices are read.

Every entry is ported on both back ends and `root.pruv` has the same types and functions as `hand/agentdl.rs`, in the same order. One language-forced difference: the hand's `List.states: Option<Vec<State>>` is `present: bool` + `states: Vec<State>` in Pruv, because an `Option<Vec<_>>` record field is refused (LMAPQY-G3). The list-end verdict takes the list's in-progress flag as a host fact. No known differences from the original; one difference by spec: the ports saturate the byte sum at the u64 maximum.

## Run

From the repository root. `run.py` reads the pinned file from the Lair checkout at `~/Projects/lair` (override with `LAIR_REPO`), checks each judged line range by number and sha256, and hands those ranges to `judge.mjs`. No Lair source is stored in this folder.

```sh
python3 bench/l3/agentdl/run.py structure   # types and functions, root.pruv against the hand
python3 bench/l3/agentdl/run.py cases       # generated + fixed cases, both back ends
python3 bench/l3/agentdl/run.py mutants
python3 bench/l3/agentdl/run.py perf --rounds 7   # Linux only (/usr/bin/time -v)
```

On a machine without the Lair git objects, make a source copy with `python3 work/gapfix14c7/prep_lair_copy.py bench/l3/agentdl` and pass it as `--lair-copy <dir>`; do not commit the copy.
