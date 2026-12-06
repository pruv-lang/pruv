# LMAP-PT · 서버 종료 시 백업 결과와 요청 메시지

Lair 커밋 `330f069f`의 `src/server/host-controller.ts`에서 `closedBackupOutcome`(32–43줄)와 `closedRequestMessage`(45–58줄)를 옮겼다. `lair-lines.ts`는 해당 줄을 그대로 보관한다. `judge.mjs`는 전달받은 소스와 한 줄씩 대조한 뒤 타입을 제거하고 두 함수를 VM에서 실행한다.

## Step 0 재설계

- 객체와 스프레드 대신 필드별 결과 코드를 반환한다. 호스트가 객체를 조립하고 `folder`, `deleted`, `WireText` 및 `HostClosedError`를 처리한다. 예외와 Promise 연결도 호스트에 있다.
- `closed_backup_kind(is_backup, has_error, outcome_kind, confirmed) -> i64`는 0(null), 1(aborted), 2(failed), 3(unknown)을 반환한다. 백업이 아니거나 오류가 없으면 0이다. 그다음 명시적인 종류를 순서대로 검사하고, 종류가 비었고 종료가 확인되지 않았으면 3을 반환한다. 나머지는 0이다. 호스트는 종류가 없을 때 빈 문자열을 넘긴다.
- `closed_backup_cause_source(kind, detail_nonempty) -> i64`는 0(없음), 1(오류), 2(상세)을 반환한다. 실패는 오류를 쓰고, 결과 미확인 상태는 비어 있지 않은 상세를 쓴다. 호스트가 해당 텍스트를 선택한다.
- `closed_request_message(has_error, error, outcome_kind, folder, deleted, has_detail, detail, confirmed) -> String`은 중단 문구, 실패 문구, 결과 미확인 문구, 일반 종료 문구 순서로 분기한다. 중단은 폴더가 비어 있지 않을 때만 삭제 결과를 붙인다. 실패는 오류, 상세, 기본 문구 순으로 선택하며 존재하는 빈 문자열도 그대로 반환한다. 일반 종료는 비어 있지 않은 오류만 괄호에 넣는다.
- Rust 포트와 Pruv 포트는 종류를 바이트로 비교하고, 가변 메시지마다 필요한 용량을 계산해 하나의 문자열에 순서대로 붙인다. 계약은 상수와 직접 반환 문자열을 고정하고, 이어 붙이는 메시지는 전체 길이와 각 구간의 바이트를 고정한다.

## KD 및 의도

| 항목 | 명세와 판정 |
| --- | --- |
| 실패한 백업 원인 | 34줄의 가드가 정의된 오류를 요구하므로 39줄의 상세와 기본 문구 폴백은 도달 불가능하다. 종류 계약은 실패 코드가 오류 존재를 함의하고 원인 계약은 실패 코드를 1에 고정한다. 판정기는 오류가 빈 문자열인 조합까지 TS의 `cause`가 오류와 같고 포트가 1을 반환하는지 검사한다. |
| 빈 값의 정규화 | 종류와 폴더의 생략 및 빈 문자열은 같은 분기로 간다. 오류와 상세의 생략 및 빈 문자열은 실패 메시지에서 구분한다. 판정기가 두 입력을 모두 생성하고 실제 TS의 메시지 바이트를 비교한다. |

지원 입력에서 의도적인 출력 차이는 없다. 원인 선택 엔트리의 범위 밖 종류 코드에는 별도 명세 행으로 0을 확인한다.

## 실행

Node 22.13 이상(`stripTypeScriptTypes`)과 Rust가 필요하다. `--lair-copy`에 고정 커밋의 소스 파일이 저장된 디렉터리를 준다.

```sh
mkdir -p bench/l3/closedreq/_lair/src/server
git -C /path/to/lair show 330f069f:src/server/host-controller.ts > bench/l3/closedreq/_lair/src/server/host-controller.ts
python3 bench/l3/closedreq/run.py --lair-copy bench/l3/closedreq/_lair --hand-only
python3 bench/l3/closedreq/run.py --lair-copy bench/l3/closedreq/_lair --backend both
```

`--pruvc`로 컴파일러 경로를 지정할 수 있다. 기본값은 `PRUVC_RS` 또는 `pruvc-rs/target/release/pruvc`다. `--only cases|mutants|perf`로 실행 대상을 선택하고 `--rounds`로 반복 횟수를 정한다. LLVM 링크에는 Clang이 필요하며 `PRUV_CLANG`으로 지정할 수 있다. 작업용 `_lair`는 검사가 끝나면 삭제한다.

판정기는 조합 전수 검사, 최대 1 MiB 경계 사례와 고정 시드 4,096개를 합쳐 종류 9,493건, 원인 9,505건, 메시지 9,493건을 비교한다. 가드, 원인, 빈 오류, 삭제, 메시지 구두점에 대해 텍스트 변이 7개를 적용한다.

## 스모크 및 갭

- `closed_request_message` M은 200바이트 폴더를 넣은 100만 건이다. LMAPJW-P1의 인라인 `string_push_str`과 LMAPIW-P1의 동일 엔트리 내 상수 메시지 분기를 사용한다. 상수 분기를 포함한 혼합 셀은 오프게이트 스모크다.
- `closed_backup_kind` tiny는 LMAPJE-P1의 작은 분기 판정으로, 형태상 오프게이트다. `closed_backup_cause_source`는 정확성 판정에 포함한다.
- 성능 하네스는 라운드마다 Rust와 Pruv 실행 순서를 바꾸고 체크섬을 대조한 뒤 호출당 중앙값을 출력한다.
