# Wheel zoom step

Each wheel sequence starts with fresh state and keeps the reported factor
fixed. The host supplies raw delta, mode, timestamp, modifiers, selector
observations and view identity. The decision returns the state and the ordered
effects (prevent the event, then optionally set the factor or run a browser
menu command). Pending app steps survive browser steps until the sequence
ends. Each event takes constant time and space with a fixed 13-step table.

The pinned Lair `fc7754176` oracle runs the original wheel functions with
recording window and event objects. The comparison includes state after each
event, including the optional pending factor. It ends before any factor
acknowledgement, subscription or listener teardown.

```sh
LAIR_REPO=/path/to/lair python3 bench/l3/wheelzoomstep/run.py
python3 bench/l3/wheelzoomstep/run.py --lair-copy /path/to/pinned/lair
```

The judge checks both full source hashes before extracting code. It compares
fixed sequences and 20,000 seeded sequences against hand Rust and proof-checked
release Rust and LLVM. Set `PRUVC_RS` to use an existing release compiler and
`PRUV_CLANG` to select Clang. The judge requires Node with
`stripTypeScriptTypes`. On a quiet Unix machine, `--bench 9` measures alternating
hand and Pruv samples, with time normalized per wheel event.
