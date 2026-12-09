# Phone progress push (pushprog)

Pinned Lair commit `ef6c8adb0`, files `src/remote/phone-push.ts` and `src/remote/phone-contract.ts`.

| Port | TypeScript lines |
| --- | --- |
| `State`, private `state_of` | phone-push.ts 57–59 (`PROGRESS_STATE`) |
| `progress_of` | phone-push.ts 188–197 (`progressOf`) |
| `clean_language`, `Lang` | phone-push.ts 252–254 (`cleanLanguage`), phone-contract.ts 508 (`PUSH_LANGUAGES`) |
| `clip_chars` and its helpers | copied unchanged from `bench/l3/pushtext` (TS `clip`, phone-push.ts 74) |

The host keeps `new Date().toISOString()` (it passes `now`), reading the turn (`progressOpen`) and `cleanPrefs`.

| Shape | Reason |
| --- | --- |
| `has_list: bool` + `activity: Vec<Activity>` | An `Option<Vec<_>>` field in an entry param record is refused (GAPFIX11-D1 / LG-11). Hand Rust uses the same shape. |
| `activity_dropped: i64` | The host passes `activityDropped ?? 0`. A pub contract cannot read an `Option<i64>` (LMAPVV-G1). |
| Title length guard before `clip_chars` | A `String` field of a `Vec` element record has no length fact (LMAPVV-G2). Hand Rust does the same compare. |

| Decision | Behavior |
| --- | --- |
| KD-1 | `PROGRESS_STATE[turn.status]` is a plain-object lookup, so inherited names such as `toString` or `__proto__` give a progress whose state is a function or `Object.prototype`. The port knows only the seven own keys and returns no progress. |

The contracts pin the state for every known status, `None` for every other status, the `steps` presence and value, `updated_at = now` for running turns, the id lengths, no step for an empty list, and the language for `ko`, `en` and every other string.

With Node type stripping, Rust, Clang, and an existing `pruvc-rs` binary:

```sh
cd bench/l3/pushprog
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf` to select a check. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Omitting `--lair-copy` reads the pinned files with `git show` in the local Lair checkout. Generated files go in `work/`.
