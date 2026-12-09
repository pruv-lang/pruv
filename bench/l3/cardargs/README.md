# App action card lines and screen arg check benchmark (LMAP-VE)

The Pruv and hand Rust ports implement five pure pieces of Lair `src/backend/app-actions.ts` at `afb593333`:
`without_doc_refs` (withoutDocRefs :493-495), `capture_line` (captureCardDetails :525-547), `split_lines` (splitCardLines
:559-566), `path_card` (pathCardDetails :572-624) and `screen_arg_problem` (screenArgProblem :711-753), plus `clip` (:298),
which is copied unchanged from `bench/l3/actionpick` (LMAP-UW) with the space / UTF-16 helpers it calls.
The host does the tx / wire texts (each card line is a key enum and its texts), joinCardLines, the isRecord / typeof reads
(each string field comes in as `Option<String>`, None when not a string), the action name -> `Action` and strip -> `Edge`
maps, the `Object.entries` order of args, `Buffer.byteLength(JSON.stringify(args without sessionId))` and the record-limit
minutes. `split_lines` returns the index of the first part of each line.

Entry shapes: `Target` / `Edge` / `Action` / `Ty` enums, `&Rect`, `&Args`, `Vec<Part>`, `Vec<Arg>`, `Vec<Spec>` records;
`Capture`, `Vec<PathLine>` (`PathLine { key, value, labels: Vec<Label> }`) and `Option<Problem>` (`Problem { why, field,
allowed }`) results. Numbers differ by lane: the hand port takes `f64` like Lair; Pruv has no f64 record fields on rs/llvm
(LMAPPLAN103-G1), so it takes the host's i64 (`Rect`: Math.round; `Arg`: floor plus a `frac` flag; `Spec`: integer bounds and
the floored maxLength). `Spec.choices` is `Vec<String>` plus `has_choices` in Pruv (no Option<Vec> record field, GAPFIX7-C)
and `Option<Vec<String>>` in hand. `Option<String>` params stand in for `Option<&str>` (K07).

Known differences (tagged rows):

- KD-1 (compared against the spec lane, not Lair): clip's `slice(0, max - 1)` cuts at a UTF-16 unit, so an astral char that
  straddles the cut leaves a lone high surrogate in Lair; the port drops that char whole.
- KD-2 (spec == Lair; hand compared, Pruv lane not compared): an area rect number with |Math.round(v)| > 2^53.
- KD-3 (spec == Lair; hand compared, Pruv lane not compared): a minimum / maximum that is not an integer within 2^53
  (2.5, NaN, Infinity, 1e21).

Untested differences (reachable, no generated rows):

- KD-4: a lone surrogate in an arg key or text (the caller sends the keys). The host hands text over as UTF-8, so it becomes
  U+FFFD (clip of an unknown key, enum match).
- KD-5: an unknown arg key over 100000000 bytes gets an empty `field` in Pruv; an enum choice over that length, or one that
  would take the joined text over it, is left out of `allowed` in Pruv (in-body length guards in `push_text` and the
  Unknown branch, GAPS LMAPVE-G1). Lair and hand return the clipped key / every choice.
- KD-6: Lair reads `args[key]` for a required name, so a value inherited through the args object's prototype counts (the
  caller's entries are assigned onto a plain object, and an own `__proto__` entry with an object value sets its prototype).
  The ports look among the own entries only and report `Required`.
- Host scope: every `enum` in the Lair source at `afb593333` is a string list (literals or spreads of id lists; `git grep`),
  so the ports match string choices only; number choices are not ported.

Judge rows are `spec<TAB>lair<TAB>packet`; the judge tags KD-1 exactly when spec and Lair differ. Fixed boundary rows come
before the random rows. The Lair functions are run from exact line cuts (asserted by line) with host stubs.
Run from this directory with Node 22.13+:

```sh
node judge.mjs
python3 run.py --only structure
python3 run.py --only cases --seed 1 --random 3000
python3 run.py --only mutants
python3 run.py --only perf --rounds 9 [--cells screen_arg_problem_M,path_card_M]
```

Set `LAIR_REPO` for the pinned Git source or pass `--lair-copy DIR` (a directory containing the pinned
`src/backend/app-actions.ts`, `src/shared/{app-action-wire,board-video}.ts`); set `PRUVC_RS` to the pruvc binary.
Build output goes under `work/`. Perf is smoke only.

- Cases: 3367 (seed 1) and 20367 (seed 7); rs/rust and rs/llvm: 0 unexplained differences
- Known differences: KD-1 64 / KD-2 5 / KD-3 117 (seed 1), KD-1 294 / KD-2 19 / KD-3 760 (seed 7); tags combine
- Mutants killed: 59/59 (all by cases)
- Structure diff vs hand: 0 (6 public signatures)
- Smoke: PC Linux, K=9: max 3.43x (rs/rust path_card_M): requires clones of each input record (LMAPVE-P1).
  rs/rust screen_arg_problem_M/L 1.73x / 1.63x: the map has no capacity and rehashes (LMAPVE-P2; hand with `HashMap::new()`
  gives 1.06x / 1.04x on the Mac); rs/llvm refs_M 1.18x, path_M 1.14x (LMAPVE-P3); other cells 0.43-1.06x;
  rs/llvm peak heap 5-6x of a few KB (LMAPVE-M1)
