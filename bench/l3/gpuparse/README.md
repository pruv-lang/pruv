# gpuparse (LMAP-BA)

Pruv port of the GPU output parsers of Lair's system-resources backend, with a hand Rust twin, a Node judge on the
exact Lair lines, mutants and perf cells.

## Pieces (Lair `/Users/spica4345/Projects/lair` at commit `5a1b2e62`, read only)

| Lair file (src/backend/system-resources/) | lines | pieces | port (root.pruv / hand/gpuparse.rs) |
|---|---|---|---|
| gpu-nvidia.ts | 5, 10-57 | `MIB`, `mib`, `splitName`, `parseNvidiaGpus`, `NvidiaApp`, `xmlText`, `parseNvidiaApps` | `mib_size`, `mib`, `split_name` + `name_of`, `parse_nvidia_gpus` + `nvidia_gpu_*`, `xml_span` / `xml_text`, `tag`, `used_mib`, `base_start`, `parse_nvidia_apps` + `nvidia_app_*` |
| gpu-mac.ts | 5-18 | `clampPercent`, `parseIoreg` | `clamp_percent`, `block_break`, `key_count`, `model`, `parse_ioreg` + `ioreg_*` |
| gpu-amd.ts | 40-62 | `UNIT`, `sizeOf`, `parseFdinfo` | `unit_of` / `unit_bytes` (fixed table), `size_of` + `size_of_has` / `size_of_value`, `slot_of`, `parse_fdinfo` + `fdinfo_*` |

Not ported: the retry state (gpu-nvidia.ts 6-8) and the command runners (`runCommand`, file reads); they are IO.
run.py holds the judged lines verbatim (`PIECES`) and asserts each piece once against the file at the commit; the judge
copy appends `export { MIB, mib, splitName, xmlText, clampPercent, sizeOf, UNIT };` for the private pieces.

## Entry shape

- `GpuSample[]` / `NvidiaApp[]` / the fdinfo record are structs with owned `String` fields, refused as entry results
  (LMAPAH-G1): one entry per field (`*_names` a bare `Vec<String>`, `*_has` a `Vec<bool>` for each nullable number,
  the number a `Vec<i64>` with 0 where null). Each entry re-parses its input; the private `parse_*` fns return the struct.
  `vendor`, `unified` and the ioreg `memoryTotal: null` are constants, asserted by the judge, not entries.
- `parseFdinfo(...) | null` -> `fdinfo_has` + `fdinfo_key` + `fdinfo_vram` (LMAPAH-G1 / LG-11 family).
- `MIB` and `COUNT_CAP` are `pub const` but not exported (LMAPAL-G2): `mib_size()` / `count_cap()`.
- `sizeOf(value: string | undefined)` takes an `Option<String>` param, refused (LMAPAS-G1): `(has: bool, value: str)`.
  `undefined` and `''` differ in the TS only by the `value.trim()` path (both give null), the pair keeps them apart.
- `UNIT` is a fixed table `unit_bytes(unit)` (0 when the unit is not one of its own keys) and the judge's `C` case
  reads the same keys from `UNIT` with `Object.hasOwn`.
- Every entry requires `len(text) <= TEXT_LIMIT` (2^30), so the spans and counts stay in i64.
- No per-element `forall` requires on an entry (LMAPI-N2 not hit).

## Known differences (judged by spec.ts, each also its own judge copy)

| row | Lair | port | spec edit |
|---|---|---|---|
| KD-1 | `trim()` and `\s` take Unicode white space too (NBSP, U+1680, U+2028, BOM, U+3000, ...) | ASCII `\t\n\v\f\r ` only | every `.trim()` -> `.replace(/^[\t\n\v\f\r ]+\|[\t\n\v\f\r ]+$/g, '')`, every `\s` -> `[\t\n\v\f\r ]` |
| KD-2 | `UNIT[unit]` reads inherited keys: `5 constructor`, `5 toString`, `5 __proto__` give `NaN` (and parseFdinfo then keeps `NaN` instead of falling back to drm-memory-vram) | own keys only: null | `Object.hasOwn(UNIT, match[2]) ? UNIT[match[2]] : undefined` |
| KD-3 | `Number(digits)` is a double: above 2^53 it rounds, above 2^1024 it is `Infinity` | i64 counts saturate at 2^53 (MiB counts at 2^33 before the scale, so bytes stay <= 2^53); the dup-pid memory sum saturates too | `Math.min(..., 2 ** 53)` around `Number(pid)`, ioreg `Number(used)`, `Number(match[1]) * unit`, the memory sum; `Math.min(Number(...), 2 ** 33) * MIB` in mib / used_mib |

`clampPercent(Number(busy))` and `Math.min(100, Number(busy))` need no row: any huge count is 100 either way. Pids that
differ only above 2^53 merge into one app on both sides (Lair by rounding, the port by saturation, KD-3 makes it exact).

## Semantics the port relies on (pinned by cases)

- `xmlText`: one left-to-right pass decoding each entity once equals the five sequential `replace`s (`&amp;lt;` ->
  `&lt;`): no earlier pass can produce a match for a later one except `&amp;`, which runs last.
- `tag(name)`: the first `<name>` whose text up to the next `<` is followed by `</name>` (the regex retries later
  `<name>`s), then trimmed.
- `/[^\\/]*$/.exec(xmlText(name))[0] || fullName`: the text after the last `/` or `\` of the raw name, decoded; entities
  hold neither byte and decode to one char, so it is empty exactly when the raw tail is empty.
- `/^(\d+)\s*MiB$/i`: `i` without `u` folds ASCII only, so `MiB` / `mib` / `MIB` and no other spelling.
- ioreg `split(/\n(?=\s*\+-o )/)`: the lookahead's `\s*` crosses blank lines.
- Each ioreg key regex takes its first match in the block; `"model"` needs at least one char between the quotes.
- parseFdinfo: `Map.set` keeps the last value per key; a line needs `:` after at least one char.

## How to run

```
python3 bench/l3/gpuparse/run.py                 # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 bench/l3/gpuparse/run.py --only cases    # or mutants / perf; --random N --seed N --rounds N --cells ...
python3 bench/l3/gpuparse/run.py --only cases --lair-copy DIR   # DIR/src/backend/system-resources/gpu-*.ts at 5a1b2e62
```

Needs `pruvc-rs/target/release/pruvc`, rustc and Node (types stripped). Output goes to `bench/l3/gpuparse/work/`
(ignored). Perf cells: nvidia csv `gpus:8` / `gpus:1000` lines, apps XML `apps:64` / `apps:10000` blocks, fdinfo
`fdinfo:1024` / `fdinfo:65536` bytes, ioreg `ioreg:8192` / `ioreg:1048576` bytes (M / L); each round repeats a cell to
about 4 MiB of input.

## Results (2026-12-04, PC Linux lane slot 1, base main e45)

Structure 60 = 60 fns, same order. Cases 4718: rs/rust and rs/llvm 0 unexplained differences (KD 1373, none `?`).
Mutants 26 (Mac): 22 detected, 4 rejected by contracts, 0 survived.

Perf, ratio = Pruv / hand (median of 9 rounds), allocs per round Pruv/hand:

| cell | rs/rust | rs/llvm |
|---|---|---|
| gpus/8 | 0.985 (=) | 1.012 (1384629/1182984) |
| gpus/1000 | 0.951 (=) | 0.961 (581464/579904) |
| apps/64 | **1.202** (=) | 0.542 (56952/56448) |
| apps/10000 | **1.056** (=) | 0.563 (331/329) |
| fdinfo/1024 | 0.948 (=) | **1.142** (=) |
| fdinfo/65536 | 0.912 (=) | **1.141** (=) |
| ioreg/8192 | 0.664 (=) | 0.620 (71540/66150) |
| ioreg/1048576 | 0.692 (=) | 0.615 (22758/22725) |

Open (cause not looked at, 2-hour cap): rs/rust apps 1.06-1.20x and rs/llvm fdinfo 1.14x are over the 1.0x floor. The
extra rs/llvm allocs are the `Vec<String>` result adopt glue (`pruv__adopt_strings`, one String per name per call).
