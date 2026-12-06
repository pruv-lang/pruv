# agy home, environment and permission rules

This LMAP-MT piece ports the pure decisions in Lair `src/backend/agy-home.ts` at commit
`417befa1`. Pinned line numbers (re-read at that commit; they differ slightly from the scan):
`agyHomeOf` 20, `agyCommonEnvironment` 57-61, the environment key filter 66-68 (line 67 is the
predicate), the `agyRulePath` character test 257-261, `AgyRuleKind` 263 and `rulesFor` 272-289.
The Node judge asserts each copied line against the Lair copy, then runs the real TypeScript
(types stripped) with fake host facts: `process.platform`, `realpath` (identity), `wire`,
`WireError`, and POSIX `join` (real) or the port's concat (spec, KD-1).

The TS counts no UTF-16 units anywhere: the rule-path test only matches ASCII (`*`, U+0000-U+001F),
so a byte check is exact.

## Encoding

| Entry | Inputs and results |
| --- | --- |
| `home_of` | `<dataDir>/engine-homes/agy/default`, one `/` unless dataDir is empty or ends in `/`. |
| `auto_update_off` | `win32` and the current `AGY_CLI_DISABLE_AUTO_UPDATE` length (0 for unset or empty): true when the call sets it to `'true'`. |
| `keep_env` | False for `CLAUDECODE`, `CLAUDE_CODE_ENTRYPOINT`, `LAIR_SESSION_ID`, `LAIR_PARENT_SESSION_ID` and `LAIR_DELEG_` plus any rest without `\n`, `\r`, U+2028, U+2029 (the regex `.*` and `$`). |
| `rule_path_ok` | 0 ok, 1 when the first bad character is `*`, 2 when it is a control character. |
| `needs_root` | True when `rulesFor` would throw: kind write (2) or main-workspace (5) with an empty root. |
| `rules_for` | Kind 0 research, 1 generate, 2 write, 3 check, 4 main-full, 5 main-workspace, 6 main-ask; extra roots as one text with line breaks; `shell_approval` and `web_policy` are the two capability tests. One line per rule: `A <rule>` allow, `D <rule>` deny, allow first. |

## Known differences (KD)

- KD-1: node `join` normalises a non-normal path (`//`, `.`, `..`); the ports concat with one `/`. The judge compares the Pruv rule (spec) and asserts real `join` equals it on normal inputs. POSIX only.
- KD-2: one empty extra root (`['']`) joins to the same text as no extra root; the judge does not send it. Extra roots cannot contain a line break (a real path cannot: `agyRulePath` rejects control characters).
- Host: an unknown kind (not 0-6) is outside the entry `requires`.

## Gaps cited

LMAPHS-G1 (byte-loop prefix match, same in hand), LMAPKF-C1 (`keep_env` and `rule_path_ok` pin only
short and empty inputs plus the clean-path case; `rules_for` pins exact lengths for generate and
main-full/main-ask, ranges for research/check; rule content rests on the Node judge), LMAPJE-P1 (tiny
`home_of`), LMAPE-G6 (the `is_char_boundary` guards at the line-break cuts always hold at run time).

## Running

```sh
python3 bench/l3/agyrules/run.py --lair-copy <dir holding src/backend/agy-home.ts>
python3 bench/l3/agyrules/run.py --lair-copy <dir> --perf
```

`--perf` is smoke only: `rules_for` main-workspace with 2000 extra roots, `rule_path_ok` on a 3.6 KiB
path, one tiny `home_of`, and `keep_env` on a matching key. rs/llvm builds pass `--cfg llvm` so the
harness reads the owned `String` through `as_slice()`.
