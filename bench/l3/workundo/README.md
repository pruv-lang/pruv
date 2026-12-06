# Work undo

Lair `9045eacf`의 `src/backend/migrate/work-undo.ts`에서 되돌리기 판정(`judgeThread`, `judgeMcp`, `judgeMemory`, `judgeProject`), 되돌릴 항목 정렬(`orderOf`), 항목 술어와 칸 검사를 가져온 벤치마크다. 이 파일은 `9045eacf`와 `HEAD`에서 같다(`git diff 9045eacf HEAD -- src/backend/migrate/work-undo.ts`가 비어 있다).

| 파일 | 역할 |
| --- | --- |
| `root.pruv`, `hand/workundo.rs` | 같은 분기를 구현한 Pruv 포트와 Rust 기준 구현 |
| `harness.rs` | `cases <file>`의 결과 출력과 `perf <rounds>`의 순서 교대 측정 및 체크섬 비교 |
| `judge.mjs`, `lair-lines.ts` | 원본 34–40, 103–134, 136–143, 162–265행을 고정 커밋 복사본과 대조한 뒤 실제 함수를 VM에서 가짜 세션·항목·ctx로 실행 |
| `cases.py`, `run.py`, `pruv.json` | 사례와 변이, 양쪽 백엔드 빌드, 변이 검증, 프로젝트 설정 |

## 실행

```sh
python3 bench/l3/workundo/run.py --lair-copy /path/to/pinned-copy --hand-only
python3 bench/l3/workundo/run.py --lair-copy /path/to/pinned-copy --backend both
```

복사본에는 `src/backend/migrate/work-undo.ts`가 원래 경로에 있어야 한다(`git show 9045eacf:src/backend/migrate/work-undo.ts`). 기본 위치는 벤치마크 폴더의 `_lair`이며 커밋하지 않는다. PC에는 Lair 체크아웃이 없으므로 복사본을 작업 트리에 둔 채 `linuxrun.sh`로 보낸다. `--only cases|mutants|perf`, `--seed`, `--random`, `--rounds`, `--pruvc`는 agentwait와 같다.

사례 한 줄은 함수 이름과 인자다. 정수는 십진수, 불리언은 `0`/`1`, 문자열은 `x` 뒤에 UTF-8 16진수(빈 문자열은 `x`), 목록은 쉼표로 이은 값(빈 목록은 `-`)이다. 판정기는 사례마다 한 줄(정수, `undo_order`는 쉼표 목록)을 출력한다.

## 함수와 코드

호스트가 `Session`·`ctx`를 읽어 만든 플래그·정수·문자열을 넘기고, 진입점이 판정 코드를 돌려준다(LMAPJE-P1 / KR-P1 / LG-P1의 플래그 인자 모양). `0`은 지울 수 있음, 나머지는 `MigrateUndoCode` 순서다.

| 코드 | 의미 | 코드 | 의미 |
| --- | --- | --- | --- |
| 1 | gone | 12 | project-rules |
| 2 | running | 13 | project-changed |
| 3 / 4 / 5 | thread-requests / -draft / -attachments | 14 | project-linked |
| 6 / 7 | thread-changed / thread-linked | 15 / 16 / 17 | mcp-applied / -called / -changed |
| 8 / 9 / 10 / 11 | project-existed / -chats / -sources / -folders | 20 / 21 | memory-changed / unknown |

18(rule-changed)과 19(common-changed)는 이 파일의 네 판정에서 나오지 않는다.

| 함수 | Lair 행 | 입력과 반환 |
| --- | --- | --- |
| `undo_order(kinds, seqs)` | 112–120 | 종류 0 기억, 1 mcp, 2 대화, 3 프로젝트(그 밖은 제외). 원래 위치 목록을 종류 오름차순·seq 내림차순·동률은 원래 순서로 |
| `is_open`, `is_target` | 107–110 | 만들었고(created) 되돌리지 않았고(undone) 건너뛴 'gone'이 아님 |
| `empty_value(kind, count)` | 122–127 | 0 undefined/null/false/'', 1 배열 count개, 2 객체 키 count개, 3 그 밖의 값 |
| `foreign_field(allowed, empty)` | 130–134 | 허용 밖이면서 빈 값이 아닌 첫 칸의 위치 또는 -1 |
| `thread_fields(allowed, empty, attach)` | 174–180 | 0 깨끗, 1 changed, 2 attachments(우선) |
| `judge_thread(...)` 21개 인자 | 163–200 | 사다리: gone, running, 턴, 초안, 첨부, 칸, 기준값, 기준 불일치, unknown(줄바꿈 뒤 본문이 없거나 폴더 없음), 출처·importedAt·경로·슬롯, linked |
| `judge_mcp(...)` 7개 인자 | 203–226 | `secret_lost`는 세 비밀 검사를 합친 플래그 |
| `judge_memory(...)` | 229–236 | rev가 숫자이고 같음 |
| `judge_project(...)` 23개 인자 | 239–265 | `rules_state` 0 none, 1 rules, 2 읽을 수 없음. `foreign_index`는 `foreign_field`의 결과 |

## 범위와 계약

예외를 잡는 `unknown` 경로(읽기 중 던짐)와 객체 접근은 호스트에 남긴다. 판정기는 호스트 읽기를 가짜 deps로 대신하고(`projectRulesState`, `samePath`, `relocateScope`, `mcpBaseline`, `mcpSecretKeysOf`, `mcpOAuthSecretKey`는 단순 스텁), 케이스의 플래그가 실제 Lair 함수 안에서 실현되도록 세션 칸·ctx를 짠다. 그래서 사례가 만든 `unknown`(21)은 `source_ref`/폴더 검사에서만 나온다.

알려진 차이: 시각(`imported_at`, `started_at`, `created_at`)은 진입점에서 i64 ms다. Lair는 ISO 문자열을 비교하므로 호스트가 변환하고, 판정기도 `toISOString()`으로 바꾼다(0 ≤ ms < 10¹⁴, 연도 4자리 구간에서 사전순이 시간순과 같다). `thread_fields`의 칸 이름은 판정기가 `engine` 등 허용 이름 5개와 첨부 이름 2개로 중복 없이 만든다(사례 생성기가 그 한도를 지킨다).

contract가 증명하는 것: 사다리 순서(앞 단계가 항상 이기는 것), 0이면 모든 단계가 통과했다는 것, `find`/`equal`의 바이트 일치, `undo_order`의 길이·범위·종류, `foreign_field`/`thread_fields`의 위치와 우선순위. 정렬 순서 자체는 `sort_by`가 없어(LMAPKG-G1 / LMAPKF-C1) 삽입 정렬을 쓰고 Node 판정기만 검사한다. 항목마다 `forall requires`는 쓰지 않았다. 문자열 탐색은 LMAPHS-G1에 따라 직접 작성한 바이트 루프이고, hand Rust는 `u8`/`usize`로 걷는다(LMAPHE-S1: `i64`로 넓히지 않음). 코드 표는 정수 상수다(LMAPIW-P1).

측정 셀은 `undo_order` L(50,000개, 삽입 정렬이라 호출당 0.3–0.4초), 판정 사다리 M(100,000개 튜플: `judge_thread`, `judge_mcp`, `judge_memory`, `judge_project`), `foreign_field`/`thread_fields` M(12칸 배열), `empty_value`/`is_target` tiny다. 변이 8개: 안정 정렬 동률 비교, importedAt 경계, 경로 검사 제거, 본문 시작 위치 경계, 프로젝트 시작 시각 경계, rev 숫자 검사, 비밀 검사 제거, 규칙 읽기 불가 코드. 안정 정렬과 importedAt 경계는 판정기가, 나머지는 증명기가 잡는다.
