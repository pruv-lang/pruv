# Install-log text port

Lair commit `8bd72631`, `src/renderer/engine-install-view.ts`

| Lines | Port |
| --- | --- |
| 28–40 (tables at 16–25) | `phase_label_code`, the label choice |
| 43–48 | `unescape_clixml` |
| 50, 53–61, 64–69 | S-element matcher, CLIXML block conversion, and `readable_tail` |
| 72–75 | `install_tail` with host-rendered strings |
| 78–81 | `searched_text` with host-rendered parts |

Inputs 0–3 mean waiting, receiving, installing, and checking. Every other phase is
unknown. The returned codes are 0 `waitTerminals`, 1 `waitRequests`, 2
`step.install.waiting`, 3–5 update receiving/installing/checking, 6–8 install
receiving/installing/checking, 9 update running, and 10 install running. Waiting
terminal counts use signed nonzero truthiness.

`locateLines` (84–86) delegates each line to host `wireLocal` and has no judged
choice. Translation (`t`, `wireLocal`), DOM, and fold state stay in the host.

Run from the repository root with Node 22.13+ and a prebuilt compiler. The driver
uses `rustc` and `clang` for the two back ends and links the repository runtime.
Set `PRUVC_RS` if the compiler lives elsewhere.

```sh
python3 bench/l3/installlog/run.py --only cases
python3 bench/l3/installlog/run.py --only mutants
python3 bench/l3/installlog/run.py --only perf --rounds 3
```

Where the Lair checkout is unavailable, pass `--lair-copy DIR` containing
`src/renderer/engine-install-view.ts` from the pinned commit. The judge asserts
each excerpt's exact lines and unique occurrence before Node strips the types
and evaluates those excerpts with host stubs. Cases use a hex wire. Use
`--seed` and `--random` to vary the default 3,000 generated cases. The mutant
run reports witnesses from either the verified build or the Node comparison.

**KD-1.** A lone UTF-16 surrogate from the TypeScript oracle becomes U+FFFD in
the ports. Node's UTF-8 encoder emits those same bytes. Adjacent high and low
escapes form one scalar.

The contracts prove the entire phase table and the exact install composition.
They pin searched-text fallback bytes for empty parts or an empty list. The text
cleanup contracts prove non-expansion, byte identity for unescape inputs under
four bytes, and byte identity for a single printable ASCII character in
`readable_tail`. Node checks the complete transformations and the successful
searched-text join. Pruv's joined outputs use the catalog's 2^40-byte capacity
limit. The suffix-sum lemma is erased at runtime, and ownership transfer from
`String` to `str` keeps the existing allocation when a decoded run is appended.

Because `searched_text` is `pub`, its `requires sum(...)` is checked at entry:
the generated code runs a second O(n) pass over the parts, on top of the
per-element length scan (LMAPGH-P1). The contract supports the capacity and push
proof; the cost of this pass is unmeasured.
