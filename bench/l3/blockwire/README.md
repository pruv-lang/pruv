# Blockwire

LMAP-QD ports the pure mappings of Lair `15d7f777`, `src/desktop/remote-lifecycle.ts` lines 17-47, to hand Rust and Pruv.

| Lair source lines | Port |
| --- | --- |
| 17-20 `remoteResolve` | `resolve_flags` |
| 26-32 `lineIn` | `blocker_key`, `blocker_count` |
| 33-40 `pieces`, `lines` | `blocker_sentence`, line appending in `blocked_sentence` |
| 44 `key` | `what_key` |
| 46 default Korean sentence and `lines.join(', ')` | `blocked_sentence` |

The Korean phrases are data copied byte for byte from the TS source into both implementations. Byte walks keep bytes as `u8` and indexes as `usize` (LMAPHE-S1); this port only appends UTF-8 with `push_str` and needs no manual byte walk. The Pruv builder threads one owned `String` through `take`/return, using `string_push_str` and `string_push_int`.

## Running

From the full Pruv repository root, with Node.js 22.13+, Python 3, Rust, Clang and Z3:

```sh
python3 bench/l3/blockwire/run.py --lair-copy DIR --seed 1 --random 600 --bench 3
```

`DIR` must hold the pinned `src/desktop/remote-lifecycle.ts`. Without `--lair-copy` the file of that commit is read from `LAIR_REPO` or `~/Projects/lair`. The judge asserts lines 17-47 one by one, then evaluates the pinned TS in Node to build the oracle. `--random` is the number of random rounds added to the boundary cases. The runner compares the Rust and Pruv lanes with the oracle on both back ends and runs the mutants. `--backend rust|llvm`, `--no-mutants` and `--only MUTANT` narrow the run. `PRUVC_RS` selects an existing compiler binary; the rs/llvm link uses `tests/llvm_lto.host_objects`.

## Known differences

| Row | Host boundary |
| --- | --- |
| KD-1 | The caller passes property presence and `=== true` of the JS values as separate flags. |
| KD-2 | The host maps key ids and counts to i18n text and calls `wireText.in`, `wire` and `wireLocal`. |
| KD-3 | The host projects `RemoteBlocker` records into parallel vectors of kind and effective count, and builds the `doorRefusal` error and detail. The sentence oracle uses counts in the range JS represents exactly. |

## Step 0: redesign list
- `(value ?? {}) as {...}` + `=== true` -> has-and-true flags: `resolve_flags(has_close: bool, close_true: bool, has_discard: bool, discard_true: bool, has_end: bool, end_true: bool) -> i64` packed bits (close 1, discard 2, end 4; a flag is set only when present AND === true; judge both).
- Nested ternary on `item.kind` (string-keyed dispatch) -> i64 kind codes (0 active-work, 1 storage-error, 2 copy-saving, 3 send-pending, 4 busy-terminals, 5 temporary, 6 unsaved; anything else behaves as `unsaved` exactly like the TS fallthrough) and fixed tables compared directly.
- `wireText.in(language, key, args)` -> not ported: `blocker_key(kind: i64) -> i64` returns the key id (0..6 in the same order as the kinds: activeWork, storageError, copySaving, sendPending, busyTerminals, temporary, unsaved) and `blocker_count(kind: i64, count: i64, items_len: i64) -> i64` the count argument (count for active-work and temporary, items_len for busy-terminals and unsaved, 0 for the countless kinds). Document that the host maps ids to the i18n text.
- `what` -> `what_key(what: i64) -> i64` (0 restart, 1 backup, 2 restore, anything else import -> 3) and the Korean verb inside the sentence builder (not a separate constant-text entry: LMAPIW-P1).
- Template-literal Korean sentence pieces -> `blocker_sentence(kind: i64, count: i64) -> String` (one owned builder; `count` is the effective count the host/judge passes: count or items length): '진행 중이거나 승인 대기인 작업 N개', '저장하지 못한 결과', '사본 저장이나 백업 중', '연결한 컴퓨터의 Lair 창에서 보낸 요청의 접수 확인 중', '프로그램이 도는 터미널 N개', '임시 대화 N개(다시 시작하면 사라져)', '연결한 컴퓨터의 Lair 창에 저장하지 않은 글 N개'. The Korean text is DATA: copy byte-exact from the TS lines (also in hand Rust); this README says so.
- `blockers.map(..).join(", ")` + final sentence -> `blocked_sentence(what: i64, kinds: Vec<i64>, counts: Vec<i64>) -> String` (read borrowed Vec<i64> params; push loop with a ", " separator rule; result `연결한 컴퓨터를 {verb}할 수 없어. {lines}.` with verbs 다시 시작 / 백업 / 복원 / 가져오기). `counts[i]` is already the effective count. Keep entry requires to the judged range (e.g. equal lengths). An empty blockers list: let the oracle show the text (`... 없어. .`).
- Error/detail/blockers record -> host.

## Smoke cells

| Cell | Input |
| --- | --- |
| `blocked_sentence-M` | 256 blockers with repeated kinds |
| `blocker_sentence-tiny` | a single blocker with varying kind and count (LMAPIW-P1 / LMAPJE-P1) |

`--bench` prints time per call and the process max RSS. Related off-gate and potential gaps: LMAPIW-P1, LMAPJE-P1, LMAPKR-P1, LMAPJW-P1/P2, LMAPIZ-P1, LMAPKH-P1.
