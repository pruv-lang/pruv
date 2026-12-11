# Scene response policy (LMAP-AIK)

`scene_csp` builds the Content-Security-Policy header value from a borrowed UTF-8
source token. The host chooses the token, constructs URLs, and transports the
header. The core writes six verbatim copies into an owned string. Fixed text
occupies 220 bytes. The contract proves the exact output size
`220 + 6 * len(source)` for the judged range through 32,768 input bytes.
Output storage and copy work are linear in the input byte length.

The oracle is Lair commit `3ecb85021f435c41d8a8c5bc25848120702037f6`,
`src/host/theme-stream.ts:16–18`. The judge checks the whole file SHA-256 before
extracting the declaration. It compares full UTF-8 byte strings over nine fixed
cases and 20,000 seeded cases (`0x4c41494b`). Lone UTF-16 surrogates are a JS
input boundary. JS preserves their code units, and encoding them as UTF-8
produces replacement scalars. The cross-language cases use Unicode scalars.

```sh
python3 bench/l3/scenecsp/run.py
python3 bench/l3/scenecsp/run.py --lair-copy /path/to/pinned/lair --show-shape
```

The full judge needs Node, the release `pruvc` (or `PRUVC_RS`), rustc and clang.
Use `--oracle-only` to verify the source pin and fixture digest without the
compiler. The mutant checks cover an omitted substitution, a media token in
the wrong position and an altered final directive.

The hand reference uses Rust's `format!`. The Pruv port reserves the exact
result size and appends seven literals and six borrowed views. Both construct
one owned result and allocate no intermediate strings. The reserve policy
and formatting structure differ from the hand reference, so timing and memory
measurement wait for structural parity.
