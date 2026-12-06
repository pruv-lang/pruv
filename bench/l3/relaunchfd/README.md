# relaunchfd

Lair 커밋 `330f069f`의 `src/desktop/linux-relaunch.ts`에서 순수 판정만 옮겼다.

| 원문 줄 | Pruv 및 hand Rust 엔트리 |
| --- | --- |
| 35–51, 파싱 43–50 | `proc_kind`, `proc_start_begin`, `proc_start_len` |
| 64–69 | `fd_flags` |
| 57–58, 94 | `fd_target_ok` |
| 82–106, 판정 90–98 | `fd_closable` |
| 109–142, 판정 124–139 | `inherit_class` |
| 353–360 | `helper_failure_kind` |

`lair-lines.ts`는 고정 원문의 줄 범위를 담는다. Node 판정기는 각 줄을 대조하고 타입을
제거해 VM에서 원문 함수를 호출한다. 닫기와 상속 수집에는 가짜 파일시스템을 주입한다.
호스트가 디렉터리 이름을 숫자로 바꾸고 정수 여부와 중복을 먼저 검사한 뒤
`fd_target_ok`가 참일 때 링크를 읽는다. 링크가 대상과 같으면 fdinfo를 읽고 두 값을
`fd_closable`에 전달한다. 파일 읽기 실패, 실제 FD 닫기, 재시작과 프로세스 처리,
오류 메시지 번역은 호스트에서 처리한다.

## NOTES

- `lastIndexOf(')')` + `text.slice(close+1).trim().split(/\s+/)` -> one reverse byte scan for the last 0x29 and one forward scan of ASCII-whitespace-separated fields (field 0 = state token, field 19 = start token); no Vec<String>, no allocation.
- Whitespace: JS trim()/\s are Unicode; the port uses ASCII whitespace only (space, \t, \n, \v, \f, \r). KD-1 (Unicode whitespace after the last ')' in /proc stat never occurs; spec judge case with U+00A0).
- unknown / gone / alive result object -> i64 kind code: 0 unknown, 1 alive, 2 gone. Rules in TS order: no ')' => unknown; fewer than 20 fields (or empty state) => unknown; state token exactly "Z" => gone; else alive. Start text stays on the host: entries `proc_start_begin(stat) -> i64` and `proc_start_len(stat) -> i64` (UTF-8 byte offset/length of field 19; -1 when not alive). KD-2: offsets are UTF-8 bytes; the judge compares the start token text.
- /^flags:\s*([0-7]+)\s*$/m + parseInt(.,8) -> `fd_flags(text) -> i64`, -1 = null. Exact regex semantics to copy (analysed): a match starts at a line start (position 0 or after \n or \r), literal "flags:", ASCII-whitespace run (may span lines), maximal [0-7] run, then an ASCII-whitespace run that either reaches the end of text, or contains a \n or \r (the `$` anchor); leftmost line wins; a line that fails (e.g. digit 8/9 follows) falls through to later lines. Value = octal digits (leading zeros allowed). KD-3: a value >= 2^53 is returned as -1 (JS rounds to double then ToInt32; the port refuses instead); spec judge asserts -1 for such inputs and asserts TS differs/rounds. Also KD-1 applies (non-ASCII whitespace / U+2028 / U+2029 treated as ordinary bytes).
- regex socket/pipe test -> `fd_target_ok(target: str) -> bool` byte loop: prefix "socket:[" or "pipe:[", then 1+ ASCII digits, then "]" and nothing after (`$` without the m flag: JS `$` matches only at the very end). 
- per-fd decision -> `fd_closable(fd: i64, target: str, link: str, flags: i64, seen_before: bool) -> i64`: 0 close it; 1 fd < 4 (number problem, host rejects non-integers itself); 2 duplicate; 3 target format; 4 link differs from target (string_eq); 5 flags null (flags == -1); 6 O_CLOEXEC present. Same order as the TS. The host calls it after reading link/flags (lazy reading stays on the host: for the order, host may pass link = "" / flags = -2 placeholder is NOT allowed; instead document that the host evaluates `fd_target_ok` first and reads link and fdinfo only when it is true, then calls fd_closable).
- collectInheritable per-fd class -> `inherit_class(fd: i64, seen_before: bool, target: str, flags: i64) -> i64`: 0 skip (fd < 4 or duplicate), 1 failed (flags == -1), 2 skip silently (O_CLOEXEC set) — use 0 for both skip cases? NO: keep them distinct: 0 skip (fd<4 / dup), 1 failed (flags null), 2 cloexec skip, 3 list (target ok), 4 other (target not closable). Check order against TS lines 124-137.
- helperFailureText selection chain -> `helper_failure_kind(code: str) -> i64`: "parent" 1, "exec" 2, "cwd" 3, "log" 4, anything else 5 (host passes "" for a non-string code). Text stays on the host (LMAPIW-P1: no constant-text entries).
- No exceptions, no Set (host passes seen_before), no regex engine.

## 알려진 차이와 판정

| 행 | 입력 | 판정 조건 |
| --- | --- | --- |
| KD-1 | stat 필드를 NBSP로 구분하거나 flags 값 앞에 NBSP가 있는 경우, U+2028/U+2029 뒤에 flags 줄이 있는 경우 | TS는 값을 찾는다. 포트의 stat은 unknown과 두 개의 −1, flags는 −1이다. |
| KD-2 | 한글 stat 상태와 시작 토큰 | TS의 UTF-16 위치 및 길이와 다른 UTF-8 바이트 위치와 길이를 확인한다. 바이트 범위를 잘라 얻은 토큰도 원문 결과와 대조한다. |
| KD-3 | 플래그 값이 2^53 또는 2^53+1 | 포트는 −1이다. TS는 2^53 이상의 수를 반환하고 2^53+1은 반올림한다. 첫 유효 줄에 초과값이 있으면 이후 줄로 넘어가지 않는다. |

## 실행

Node에서 `node:module.stripTypeScriptTypes`를 지원해야 한다. 아래 `PINNED`는
고정 커밋의 파일을 원래 경로에 담은 디렉터리다.

```sh
python3 bench/l3/relaunchfd/run.py --lair-copy "$PINNED" --hand-only
python3 bench/l3/relaunchfd/run.py --lair-copy "$PINNED" --backend both --pruvc /path/to/pruvc
```

`--only cases|mutants|perf`로 단계를 선택하고 `--rounds`로 성능 라운드 수를 지정할
수 있다. 케이스는 stat 1517개, flags 1525개, FD 2270개, helper 1509개다.
이 중 KD는 7개이며 전체 엔트리 호출은 14,395회다. 변이 8개는 verifier 또는 판정기로 검사한다.

## 성능과 갭

- `proc_start_begin` L은 comm에 닫는 괄호와 공백이 있는 stat 100,000개를 사용한다.
- `fd_closable` M은 FD 200,000개를 사용한다. 두 셀 모두 라운드마다 hand/Pruv 선행 순서를 바꾸고 체크섬을 비교한다.
- `fd_closable`과 `inherit_class`는 인자가 여러 개인 작은 엔트리로 모양상 게이트 대상에서 제외한다(LMAPJE-P1 / KR-P1 / LG-P1). M은 스모크다.
- LMAPIW-P1은 `helper_failure_kind`가 숫자 코드만 반환하는 설계에 해당한다.
