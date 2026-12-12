# LMAP-RB · Read-aloud decisions

Ports voice selection, long-sentence splitting, and the letter/number filter from Lair `5f14b25b:src/renderer/read-aloud.ts`. The host supplies local voices, the selected setting, and sentence pieces. Speech synthesis, settings storage, DOM processing, segmentation, timers, and playback state stay on the host.

Hand Rust walks UTF-8 bytes as `u8` and uses `usize` positions, with standard-library scalar iteration over the same bytes. The split budget counts UTF-16 units. It defaults to the source's 200 in the judge. Both cores borrow input slices and allocate the returned sentence parts. The harness adapts records to the generated backend bindings and converts the Pruv `Option<i64>` index to `Option<usize>`.

The judge checks the pinned source lines, strips TypeScript types, and compares both implementations to the source on deterministic boundary cases and seeded random cases. Surrogate boundaries and Unicode split trimming have separately tagged spec cases. The keep filter covers ASCII letters and digits, Latin-1 letters, Hangul compatibility jamo and syllables, basic CJK ideographs, and fullwidth letters and digits. Language tags in the gate are ASCII. See NOTES-GAPS.md (`pruv-internal/notes/bench/l3/voicepick/NOTES-GAPS.md`) for the limits and verification results.

Use Node with `stripTypeScriptTypes`, both Rust and Clang toolchains, and set `PRUVC_RS` to the prebuilt compiler when it is outside the checkout.

```sh
python3 bench/l3/voicepick/run.py --only cases
python3 bench/l3/voicepick/run.py --only mutants
python3 bench/l3/voicepick/run.py --stage-lair bench/l3/voicepick/.lair
python3 bench/l3/voicepick/run.py --only cases --lair-copy bench/l3/voicepick/.lair
python3 bench/l3/voicepick/run.py --only perf --rounds 7
```

Supply `--lair-copy DIR` on a machine without a Lair checkout, with the staged file at its original path under `DIR`. Use `--seed` and `--random` to vary case generation. The Linux smoke reports timing, allocation count, peak heap, and max RSS. Voice binding conversion is outside the measured call loop.
