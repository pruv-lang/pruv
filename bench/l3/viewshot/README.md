# Viewshot

A port of the pure decisions in Lair's remote browser view (`src/desktop/browser/remote-view.ts`, Lair commit `15d7f777`) to hand-written Rust and Pruv. `src/shared/input-limits.ts:5` (`REMOTE_TEXT_TOTAL_MAX` = 20000) is passed as the `total_max` param.

| Lair source (line at 15d7f777) | Port |
| --- | --- |
| constants 20-31 | `shot_side_min`, `shot_side_max`, `shot_quality`, `emu_slack`, `text_chunk_max` |
| `jpegSize` 44-62: first 4096 base64 chars, SOF0/1/2 walk | `b64_value`, `jpeg_size` (packed `width*65536+height`, 0 for none), `jpeg_fit` |
| capture `side` 266, keep-jpeg test 277 | `shot_side`, `jpeg_fit` |
| device scale and keep decision 201-207 | `emu_dsf_milli`, `emu_keep` |
| `remoteInput` 303-377: text total cap and chunks, modifier fold, text drop, chord, redo flag, click clamp | `input_flags`, `text_verdict`, `text_chunk_end`, `name_bit`, `modifier_bits`, `command_code`, `key_decision`, `click_count`, `mouse_plan` |
| `unit` clamp, pick 432-434, crop 451-453 | `finite_or_zero`, `viewport_ok`, `unit`, `unit_scale`, `pick_box`, `crop_css` (`Box4`) |

Not ported: tabs, leases, timers, promises, `BrowserInputError` mapping. The host passes numbers and maps result codes.

## Running

Needs Node.js 22.13+, Python 3, Rust, Clang and Z3.

```sh
python3 bench/l3/viewshot/run.py --lair-copy /path/to/pinned/lair --seed 1 --random 600 --bench 3
```

`--lair-copy` must hold `src/desktop/browser/remote-view.ts` and `src/shared/input-limits.ts` at 15d7f777 (the PC has no Lair checkout). Without it the commit is read from `LAIR_REPO` or `~/Projects/lair`. The judge pins the exact Lair lines, asserts them line by line, builds the oracle from them, and compares bit patterns (f64 too). `--backend rust|llvm`, `--no-mutants`, `--only MUTANT` narrow a run. rs/llvm links through `tests/llvm_lto.host_objects`. `--bench` prints time and max RSS (`VmHWM`) per cell, smoke only.

Entries and packed results: `jpeg_size` = `width*65536+height` or 0; `mouse_plan` = `phase + named*4 + buttons*16 + count*256`; `key_decision` = `text + command*2`.

## Known differences

- **KD-1.** A lone surrogate cannot be in a `str`; astral characters are modelled as two UTF-16 units (low bytes each) in `jpeg_size`.
- **KD-2.** `emu_keep` uses integer milli-scale; float noise exactly at the scale-diff boundary differs in 75 judge cases (spec judge).
- **KD-3 / KD-4.** Same for `emu_dsf_milli` and `shot_side` (0 triggered so far).
- Scales are quantized to 1/1000 at the host; width and height are integers; NaN `clickCount` is excluded; `commandOf['constructor']` is unreachable through `keySpec`.

## Implementation notes

Both implementations walk base64 bytes as `u8` with `usize` positions and never widen to `i64` (LMAPHE-S1). `jpeg_size` decodes the UTF-16 low bytes into a fixed `[0u8; 3072]` buffer inline. The f64 cells run on both back ends here (no LG-26 problem seen).
