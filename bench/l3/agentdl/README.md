# LMAP-QY agentdl

Splits out of Lair `5f14b25b:src/desktop/browser/agent-downloads.ts`: the download limits, request byte summing, the file-count refusal, retiring and dropping request lists, the in-progress test, download state and display lines, and the wait condition. Electron events, file handling, map updates, i18n and time reads stay on the host.

Byte values in hand Rust are `u64` counts. This piece has no raw byte walk; when raw bytes are walked the rule is `u8` with `usize` positions. List positions and file counters are `usize`. The received array is not copied; slices are read.

`root.pruv` gives, on both backends, the limit constants and byte limit, the per-key retire/drop verdicts, the display-line kind, the list-end marker, whether to wait and request byte summing (`Entry.total: Option<u64>`, LMAPQY-G1 re-port). The file-count refusal, the in-progress search and bulk list retire/drop are verified only in the Rust reference (gaps G2-G3 in NOTES-GAPS.md). The list-end verdict takes the list's in-progress flag as a host fact. No known differences from the original.

## Run

From the worktree root, copy the pinned source. `run.py` compares the lines of that source one by one with the judge text kept in `lair-lines.json`. The Linux runner carries the source copy. The `_lair` staging folder is not committed.

```sh
src=src/desktop/browser/agent-downloads.ts
mkdir -p bench/l3/agentdl/_lair/src/desktop/browser
git -C /Users/spica4345/Projects/lair show "5f14b25b:$src" > "bench/l3/agentdl/_lair/$src"

gate=/Users/spica4345/Projects/pruv/work/gate/linuxrun.sh
bash "$gate" -C "$PWD" -- 'python3 bench/l3/agentdl/run.py cases --lair-copy bench/l3/agentdl/_lair'
bash "$gate" -C "$PWD" -- 'python3 bench/l3/agentdl/run.py mutants --lair-copy bench/l3/agentdl/_lair'
bash "$gate" -C "$PWD" -- 'python3 bench/l3/agentdl/run.py perf --rounds 7'
```

Run `perf` after `cases` and `mutants`. Without `--lair-copy`, `git show` reads the local Lair repository. The three unported perf cells are recorded in [NOTES-GAPS.md](NOTES-GAPS.md).
