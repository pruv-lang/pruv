# LMAP-AFA Theme pixels

The Lair oracle is commit `fc7754176`, `src/desktop/theme/image-render-preload.ts` lines 25–35, 47–50 and 53–59. The boundary is the decoded RGBA view. Decoding, range margins, blur, encoding and Electron IPC belong to the host. The runner hashes the complete original file before extracting the TypeScript.

| Lair function | Hand Rust and Pruv shape |
| --- | --- |
| `channelRange` | Borrow a byte slice, scan three RGB channels per four bytes, return two byte extrema. The empty result is `(255, 0)`. |
| `hasTransparency` | Borrow a byte slice, read each fourth byte and return at the first nonopaque pixel. |
| `premultiply` | Borrow a fixed mutable byte slice, branch on alpha and direction, walk the three color channels and write in place. |

All three input slices contain complete pixels. The body allocates nothing. Premultiplication adds 127 before dividing by 255. Undo adds half the positive divisor before division and saturates to 255. For integer color channels and alpha, these round the same bounded nonnegative products as the TypeScript.

Run from the repository with a release Pruv compiler, Z3, Rust, Clang and Node 26 available.

```sh
python3 bench/l3/themepixels/run.py
```

Pass `--lair-copy DIR` to read the same pinned source at its repository-relative path under `DIR`. Use `PRUVC_RS` to select a compiler or `LAIR_REPO` to select a Lair repository. The judge runs ten fixed witnesses and 20,000 seeded cases, varying the length and offset of the view and checking the full guarded byte buffer. It checks named TypeScript and Pruv mutations. The missing-saturation TypeScript control models a wrapping byte write because a normal typed clamping write would mask that mutation. In Pruv the range proof rejects removing saturation.

On a quiet machine, `--perf` measures alternating hand and Pruv runs after both correctness lanes pass. It uses a 4,096-pixel view per call, an opaque full scan for transparency, and a mixed-alpha view reused across in-place calls. The runner reports median time per call, allocation calls and added live heap in the timed region, and whole-process peak RSS.
