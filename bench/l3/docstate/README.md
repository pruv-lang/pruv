# LMAP-QZ / LMAP-ADX · Document state labels

Ports the pure document state and chip labels, title decisions, kind label, failure label and spreadsheet column names from Lair `fc7754176:src/renderer/sources.ts`. The title facts carry reason and missing-range visibility, OCR line kind and counts, rounded confidence and each note's disposition. A partial document whose reason key says that no text could be read gets its own idle-toned state; the key comparison is in the port. The harness applies those decisions to the original text fields.

Hand Rust walks bytes as `u8` and uses `usize` positions. Column names use the same five-byte stack buffer and reverse traversal in both implementations for indices up to 1,000,000. OCR confidence is judged on finite values from 0 to 100.

The Node judge loads the source ranges that `run.py` pins by line number and sha256 and compares the complete state text, tone, chip text, tone and title. It uses the pinned `wireTextList` from `backend-text.ts` with a deterministic `wireLocal` stub. Translation keys and all their arguments are compared. DOM, transport and rendered translations stay on the host.

```sh
export PRUVC_RS=/path/to/pruvc
python3 bench/l3/docstate/run.py --only structure
python3 bench/l3/docstate/run.py --only cases
python3 bench/l3/docstate/run.py --only mutants
python3 bench/l3/docstate/run.py --stage-lair bench/l3/docstate/.lair
python3 bench/l3/docstate/run.py --only cases --lair-copy bench/l3/docstate/.lair
# Linux smoke lane
python3 bench/l3/docstate/run.py --only perf --rounds 9
```

Use Node 22.13 or newer, Rust and Clang. `LAIR_REPO` selects the local checkout used for `git show`. On a machine without Lair, transfer the staged directory and pass it as `--lair-copy`. `--seed` and `--random` control the seeded document and column cases. Both backends link through the repository benchmark path.
