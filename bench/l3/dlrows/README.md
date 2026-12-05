# Download rows (LMAP-IE)

The hand Rust and Pruv ports use Lair commit `8bd72631`.

- `src/desktop/browser/downloads.ts` lines 14–19, 55–56, 67–81,
  160–205, 217–232, and the `control` method starting at 279.
- `src/renderer/browser-library.ts` lines 84–93, 254–269, and 336–354.
- `src/shared/preview-tab.ts` lines 245 and 256 define the state and action order.

The host supplies type and presence flags, Electron observations, and file access
outcomes. It retains the source record values, emits notifications, and localizes
label codes. Group row slices in scope insertion order and intern each pair of
scope and original ID to an integer. The result contains original indexes in
drop notification order. Repeated IDs within a scope share an interned value.
The start-time column contains order-preserving keys. Integer timestamps can
be passed directly. If a column can contain fractional nonnegative timestamps,
encode the entire column as IEEE 754 binary64 bits interpreted as signed
integers, with both signed zeros encoded as zero.
The benchmark entry uses equal-length columns and nonnegative limits, with
at most 1,048,575 rows per call.

State and action codes are zero-based indexes into the pinned tables. The row
button mask uses action bits 0–4 and receive bit 6. Decode receive at the show
position. The read result is −1 on rejection. Otherwise its low three bits
are the normalized state and its upper bits encode origin, URL, path, total,
end time, session ID, and tab ID, in that order. Received and start time are
required and retained by the host. Pass a valid UTF-8 URL when the URL kind flag
is set. URL length counts UTF-16 units.

The byte formatter accepts nonnegative integer byte counts in the safe JS
integer range. For fractional, negative, non-finite, or out-of-range input the host passes
−1, which the port renders as `invalid`. Below 1 KiB the formatter returns the
number for the localization placeholder. The KB and MB suffixes come from Lair.

```sh
python3 bench/l3/dlrows/run.py
python3 bench/l3/dlrows/run.py --only mutants
python3 bench/l3/dlrows/run.py --only perf
```

The runner uses Node 22.13 or newer, Rust, the Pruv Rust compiler, and Clang for LLVM. Set
`PRUVC_RS` to a compiler built from this tree to reuse a release build. By default
it builds one offline in temporary storage under this directory. It reads the
pinned source from the checkout in `LAIR_REPO` (default `~/Projects/lair`).
On Linux without a Lair checkout, append `--lair-copy /path/to/copy` to use a
directory containing the three pinned files at their original `src/…` paths.
The judge checks the pinned source before evaluating it with host fakes.

Smoke measurements alternate the hand and generated runners per round. They
remain provisional until a quiet REMEAS run.
