# Push text

Pinned Lair commit `8bd72631`, file `src/remote/phone-push.ts`.

| Port | TypeScript lines |
| --- | --- |
| `group_code` | 67–71 |
| `clip_chars` | 74 |
| `reply_line` | 80–95 |
| `error_line` | 98–101 |
| `done_key_fits`, `done_key` | 104–108 |
| `passes_prefs` | 114–122 |
| `body_key_code` | 125–128, constants at 22–36 |
| `push_plan`, `push_title` | 153–174 |
| `progress_fields` | 181–185 |

| Decision | Behavior |
| --- | --- |
| KD-1 | UTF-16 title and host limits stop before a code point that would straddle the cut. The key uses a 64-byte UTF-8 limit. |
| KD-2 | A cleaned reply line qualifies on an ASCII letter or digit or any non-ASCII byte. A symbol-only line such as an emoji can qualify under this rule. |
| KD-3 | Inherited Object prototype names use the generic key and Korean fallback. The pinned JavaScript exposes inherited members through its plain-object lookup. |

The host supplies the hexadecimal session digest and assembles notification objects from the plan. Suffix code 2 in plan cell 5 is reserved for a checks tag. The pinned grouping puts checks in the issue group, so the builder never emits that code. The public text contracts bound output size and prove nonempty results for representative one-byte inputs. The judge checks full string content. It compares the complete notification and progress objects, including field presence and both parts of the localized body.

With Node type stripping, Rust, Clang, and an existing `pruvc-rs` binary:

```sh
cd bench/l3/pushtext
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf` to select a check. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Omitting `--lair-copy` reads the pinned file with `git show` in the local Lair checkout. Generated files go in `work/`.
