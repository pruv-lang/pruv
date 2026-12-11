# Address submit route (LMAP-AFS)

This cut ports `addressSubmitMode` from Lair `fc7754176`,
`src/renderer/browser-address-lock.ts` lines 17–21. The localized lock
producer and navigation remain outside the cut.

The caller passes tab presence, the raw lock, owner presence and borrowed
owner text, and the takeover tag (0 absent, 1 starting, 2 held). With no
tab, the owner and takeover values are ignored. With no owner, the owner
text is ignored. The result tags decode to 0 null, 1 move, and 2 open.
Every nonempty lock suppresses submission. Without a lock, a missing tab
opens, and a present tab moves if it has no nonempty owner or takeover is
held. An owned tab still opens during starting. Whitespace is significant
in either input. These are the pinned source's intended decisions, with no
known output differences in the UTF-8 input domain.

The predicate reads lengths and tags in constant time and allocates
nothing. The harness decodes fixtures before measurement. It uses UTF-8
text, so lone UTF-16 surrogates are outside its input representation.

```sh
python3 bench/l3/addressroute/run.py
python3 bench/l3/addressroute/run.py --lair-copy /path/to/pinned/lair
python3 bench/l3/addressroute/run.py --lair-copy /path/to/pinned/lair --bench 9
```

Set `LAIR_REPO` to override the Git checkout or use `--lair-copy` for
the pinned source file without Git. Both modes hash the whole file before
extracting the TypeScript decision. The runner checks 33 fixed and 20,000
seeded cases (seed 294238) against hand Rust and proof-checked release Rust
and LLVM. Timing alternates hand and generated calls on the same decoded
fixed cases and first 256 seeded cases, on a quiet Unix machine.
