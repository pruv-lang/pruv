<!-- hand Rust는 바이트를 u8 / usize로 순회하며 i64로 넓히지 않는다 (LMAPHE-S1). -->
# LMAP-OZ · MCP 가져오기 원장 계획

Lair `ebf521df:src/backend/migrate/work-mcp.ts`의 순수 판정을 옮겼다. 기준 Pruv는 `2437b2e7`이다.

| 엔트리 | Lair 행 | 반환값 |
| --- | --- | --- |
| `import_refusal(undo_running, importing, has_line)` | 52–54 | 0 진행, 1 busy, 2 scan-gone. busy가 우선이다. |
| `committed_verdict(recorded)` | 65, 96, 106 | 0은 refused 'none'과 결과 반환, 1은 원장 재기록을 거쳐 run 읽기. recorded는 커밋 콜백 호출 여부다. |
| `outcome_plan(result_code, has_server_id, server_found, has_code)` | 78–89 | 비트 0–1은 imported=0, already=1, failed=2. 비트 2는 targetRef, 비트 3은 undo, 비트 4는 code를 설정한다. |
| `secret_fix(code_is_secret_failed, has_undo)` | 100–104 | 비트 0은 needs_action으로 재기록, 비트 1은 undo를 유지하고 secretKeys를 비운다. |
| `source_kind_end(key)` | 76 | 첫 ASCII 콜론의 UTF-8 바이트 오프셋. 콜론이 없으면 전체 바이트 길이. |
| `baseline_flags(has_auth, confirm_writes)` | 31–36 | 비트 0은 auth, 비트 1은 confirmWrites. revision, label, slug, enabled, defaultPolicy, scope는 항상 포함된다. |

호스트는 imported를 0, already를 1, 기타 결과를 2로 변환한다. targetRef는 0 또는 1에 ID가 있을 때 설정한다. undo는 0에 ID와 서버가 모두 있을 때 설정한다. code는 2에 비어 있지 않은 코드가 있을 때 설정한다. 호스트는 필요하면 호출부에서 입력 플래그를 합성해 전달할 수 있다. 공개 엔트리는 표의 6개다.

호스트가 `seq = index + 1`을 계산하고, scan의 줄 조회와 폴더 호출(45–49행), UUID와 Date, 원장 입출력과 quiet 예외 처리, undo Map, 설정 객체와 JSON.stringify 비교, MCP 호출과 importing 상태를 관리한다. 판정기는 UUID와 시각을 고정한다.

## 실행

`python3 bench/l3/workmcp/run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]`

`--lair-copy`는 `src/backend/migrate/work-mcp.ts`가 있는 디렉터리다. 생략하면 작업에 제공된 소스 복사본을 찾고, 없으면 로컬 Lair 저장소에서 핀을 읽는다. Node 22.13 이상에서 `node judge.mjs <work-mcp.ts> <cases.json>`로 판정기만 실행할 수 있다. 입력은 `{flags, rows}` 배열이다. flags 비트 0–3은 undo 실행 중, import 실행 중, 줄 존재, 커밋 콜백 실행이다. 각 행은 `[결과 코드, ID 상태, 옵션, 커밋 코드, 최종 코드, 키 hex]`이며 빈 키는 `-`다. ID 상태는 0 누락, 1 존재, 2 빈 문자열이다. 옵션 비트 0–4는 서버 제공, auth, confirmWrites, secretKeys, 빈 label이다. 코드 입력은 0 누락, 1 빈 문자열, 2 기타, 3 mcp-secret-failed다.

판정기는 SHA-1로 검증한 31–36행과 38–112행을 실행한다. 가짜 원장이 insertRun, insertItem, completeItem, finishRun을 기록한다. 같은 정규화 형식으로 scan 결과, read 호출과 최종 반환을 출력하며 Rust 하네스는 각 입력에 `hand<TAB>pruv`를 출력한다. baseline의 필드 값과 순서도 비교한다.

`outcome_plan`과 `import_refusal`의 작은 반복 호출은 LMAPJE-P1 / LMAPKR-P1 스모크 셀이다. 생성한 키를 순회하는 `source_kind_end_m`은 LMAPHS-G1 스모크 셀이다. 세 셀 모두 게이트 밖이다.

