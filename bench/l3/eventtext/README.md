# Phone event text (eventtext)

Pinned Lair commit `ef6c8adb0`, file `src/remote/phone-events.ts`.

| Port | TypeScript lines |
| --- | --- |
| `dedupe_watch_ids`, `Raw` | phone-events.ts 36–43 (`dedupeWatchIds`) |
| private `is_attention`, `wants_text1` | phone-events.ts 134–136 (`wantsText1`) |
| `text_pick`, `Conn`, `Texts`, `Pick` | phone-events.ts 139–145 (`textFor`) |

The host keeps reading the unknown watch list (it passes `typeof id === 'string'` and the text, `""` for any other value), the rest of the `EventConn` record, and the reply that uses the picked text.

| Shape | Reason |
| --- | --- |
| `text_pick` returns `Pick`, not the text | A borrowed `-> ref str` entry result from a record param is refused (K07). Hand Rust uses the same shape; the host reads the field. |
| `Raw { is_string, text }` | The watch list is `unknown[]`; only the string test and the text matter. |
| `HashSet<ref str>` without a capacity | Sets have no capacity reserve (LMAPVA-P2). Hand Rust reserves. |

No known differences: every judged row has the spec lane equal to the Lair lane.

The contracts pin the empty list, the result length bound, `None` for a first element that is not a non-empty string, and the pick for every connection kind and text presence.

With Node type stripping, Rust, Clang, and an existing `pruvc-rs` binary:

```sh
cd bench/l3/eventtext
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf` to select a check. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Omitting `--lair-copy` reads the pinned file with `git show` in the local Lair checkout. Generated files go in `work/`.
