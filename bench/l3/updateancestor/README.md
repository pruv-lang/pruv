# Linux update ancestry decision

This judge extracts the candidate decision at `src/desktop/update/other-running.ts:30–37` from Lair commit `7fa158399edf42f48dcb5cccaa22a0f38df8323d`. It checks the complete source blob's SHA-256 before executing the original code with scripted process observations.

Run either mode from this directory with Python 3, Node.js and rustc:

```sh
python3 judge.py --lair-git /path/to/lair
python3 judge.py --lair-copy /path/to/other-running.ts
```

The judge compares the typed verdict and every parent or existence request across 17 fixed and 20,000 seeded cases, then checks four mutations. The independent Rust decision keeps the nullable parent and a shared observation service. It checks at most 64 ancestors above PID 1 and uses constant auxiliary state. The tests use a script for changing process observations and never read procfs.

The exact shared service shape is blocked by the current trusted host record field types (R-6d-4), and LLVM rejects trusted host records. See `repro/` for focused compiler inputs. Generated decision and timing coverage are pending language support.
