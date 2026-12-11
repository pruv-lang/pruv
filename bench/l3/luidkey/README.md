# Windows adapter LUID key

LMAP-AEU ports `luidKey` from Lair `fc7754176`,
`src/backend/system-resources/gpu-windows.ts:55–61`. The entry takes the
original text and returns an optional owned key. One pass over the Unicode
scalars recognizes the ECMAScript whitespace set, sign, prefix and digits.
Wrapping multiplication and addition retain exactly the low 64 bits.
Formatting writes the high word first and emits eight lowercase hex digits
per word. A grammar failure leaves the output absent.

The judge pins the full oracle file before cutting out its TypeScript.
Three D/E fixtures also run the original `parseWindowsGpu` implementation
with the original decision and with each lane's result. They check the
device name, NVIDIA flag, memory total and fallback after a failed key.
The seeded cases include captured Windows counter cells, generated signed decimal counter
strings and long radix inputs. A lone-surrogate negative control uses the
JS oracle only, because native `str` accepts Unicode scalar text.

With Node supporting `stripTypeScriptTypes`, a proof-capable release Pruv
compiler, rustc and Clang, run from the repository root:

```sh
python3 bench/l3/luidkey/run.py --lair-copy /path/to/lair-copy
python3 bench/l3/luidkey/run.py --only structure
python3 bench/l3/luidkey/run.py --only perf --lair-copy /path/to/lair-copy
```

The copy must retain the original `src/` path. Alternatively, `LAIR_REPO`
selects a Git checkout with the pinned commit. `PRUVC_RS`, `RUSTC`,
`CLANG` and `NODE` select executable paths. `--seed` and `--random` change
the corpus. `--hand-only` runs the independent Rust lane.
The performance lane requires Linux with GNU time and at least five
alternating rounds. It reports median time and allocation events per call,
peak live heap above the prepared-input baseline, and process max RSS.
