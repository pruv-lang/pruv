# Browser managed store change (LMAP-AFT)

This cut ports `sameStore` from Lair `fc7754176`,
`src/renderer/browser-manage-sync.ts` lines 14–18. Notification dispatch,
source suppression, storage lookup and rendering remain outside the cut.

The caller sends the two borrowed UTF-8 keys and scalar tags for the change
kind (0 origins, 1 site, 2 vault, 3 clear, 4 storage) and mode (0 null,
1 project, 2 shared). Storage always matches. Origins require equal keys.
Site, vault and clear also match across keys when the mode is shared.
Equality is exact, including case, spacing and Unicode composition.
These are the pinned source's intended decisions, with no known output
differences in the UTF-8 input domain.

The predicate allocates nothing. Its worst-case time is linear in key
length, with constant time for storage. The harness decodes fixtures
before measurement and supplies independently stored nonempty keys, even
for equal inputs. Lone UTF-16 surrogates are outside the UTF-8 representation.

```sh
python3 bench/l3/storechange/run.py
python3 bench/l3/storechange/run.py --lair-copy /path/to/pinned/lair
python3 bench/l3/storechange/run.py --lair-copy /path/to/pinned/lair --bench 9
```

Set `LAIR_REPO` to override the Git checkout or use `--lair-copy` for
the pinned source file without Git. Both modes hash the whole file before
extracting the TypeScript decision. The runner checks 120 fixed and 20,000
seeded cases (seed 295238) against hand Rust and proof-checked release Rust
and LLVM. Timing alternates hand and generated calls on the same decoded
fixed cases and first 256 seeded cases, on a quiet Unix machine.
