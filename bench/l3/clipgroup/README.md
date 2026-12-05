# LMAP-JY: scene attachment clip grouping

Port of `groupAttachments` and its inner `groupOf`, lines 38-60 of `src/renderer/attachment-clips.ts` at Lair `8bd726318597f67d989e4899e36a423cdec03a51`. Hand Rust is `hand/clipgroup.rs`; Pruv is `group_attachments` in `root.pruv`. The host keeps the attachment objects, chips, panels and thumbnails.

## Input and output

The host appends the excluded attachments after the pending ones and lends four arrays of equal length: scene flag `has_scene`, clip key `keys`, scene time `ms` and video length `duration`. At most 20,000 attachments. `has_scene` 0 is a plain attachment and `pending` is the number of pending attachments. The host maps the returned 0-based indexes back to attachment objects.

```
[entry_count, group_count, ...entries, ...first_durations,
 ...sent_ends, ...off_ends, ...sent_indices, ...off_indices, ...all_indices]
```

In `entries`, a value of 0 or more is the index of a plain attachment and a negative value `-1 - g` is group `g`. `sent_ends` and `off_ends` each hold `group_count` cumulative end offsets. The `all` end offset of group `g` is `sent_ends[g] + off_ends[g]`.

| Original behaviour | Class and port |
|---|---|
| A group with pending scenes sits at its first pending scene; groups with only excluded scenes follow, in first-seen order of the excluded list. | Intent. Plain pending attachments keep their order; plain excluded attachments are dropped. |
| A group's `durationMs` comes from the first scene seen for it. | Intent. The first input scene's length is kept even when another scene is earliest in `all`. |
| `all` is ascending by time; equal times keep pending before excluded, each list in input order. | Intent. Hand and Pruv both use a stable insertion sort. |
| Times and lengths are JS `number`s. | KD-1. The host and the judge use JS safe integers, with a single representation of zero. Fractions, non-finite values and values outside the safe range are outside the input range. The judge runs the original unchanged inside that range. |

Clip keys are UTF-8 strings; the empty key is allowed. The hash map borrows keys from the input array. A host that already holds collision-free integer clip keys could be given a separate entry; the current entry takes string keys.

The indirect-key stable sort order and tie order are judged against Node (`LMAPJR-V1`). The judge checks lines 38-60 of the original line by line, removes only the type syntax and runs it. It compares the whole result vector, so entry order, per-group lengths, group boundaries and all three index lists are checked.

## Shape and cost

Both implementations assemble the flat result with one index loop that has seven branches. Idiomatic hand Rust would use `extend_from_slice`, but rs/llvm rejects `vec_extend_from_slice` (SPEC R-6e-18), so the shared form is used on both back ends. Ratios below 1.0x are therefore not ratios against idiomatic hand Rust. Members are collected in O(groups * n) followed by insertion sort: fine at the app limit of 16 attachments, quadratic in the worst case (200 attachments with 200 different clips).

## Running

```
python3 bench/l3/clipgroup/run.py
python3 bench/l3/clipgroup/run.py --only cases --lair-copy DIR
python3 bench/l3/clipgroup/run.py --only hand --lair-copy DIR
python3 bench/l3/clipgroup/run.py --only mutants --lair-copy DIR
python3 bench/l3/clipgroup/run.py --only structure
python3 bench/l3/clipgroup/run.py --only perf
```

The default run compares structure, verifies and checks the cases on rs/rust and rs/llvm, runs the M/L perf smoke and runs the mutants on rs/rust. `--only hand` builds just the hand version with `rustc` and compares it with Node. Without a Lair checkout, put the file from the commit above at `DIR/src/renderer/attachment-clips.ts`. Cases are boundary cases plus fixed-seed random cases; change the seed and count with `--seed` and `--random`. The full run needs `pruvc-rs`, `rustc`, Node and, for rs/llvm, Clang.

Perf smoke cell M is 16 attachments with 3 clips and cell L is 200 attachments with 12 clips. Input setup is outside the timed region and the hand / Pruv order alternates per round. Set `CLIPGROUP_PC_LINUX=1` in the command run through the PC Linux wrapper to label the output. These are smoke numbers; counted numbers come from a REMEAS-n run.
