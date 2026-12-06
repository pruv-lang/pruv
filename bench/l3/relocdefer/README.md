# relocdefer · LMAP-OH

Lair `33d3e35c`의 프로젝트 폴더 위치·이름 변경 예약에서 세 판정을 Pruv로 옮겼다. 판정 뒤의 상태 변경과 부수 효과는 호출자에서 처리한다.

| Lair `src/backend/project-relocate/deferred.ts` | 포트 | 호스트 처리 |
| --- | --- | --- |
| 32–41 | `reserve_verdict` | 예약 Map 조회·갱신, 프로젝트 ID 정수화, 오류 생성 |
| 44–68 | `recheck_verdict` | 프로젝트·경로 조회, 대상 계산, scope·inside·blocks·plan ID 계산, 최종 계획 조립 |
| 74–90 | `take_verdict` | 세션 및 turn ID 조회·비교, 예약 삭제, 재검사, commit, 실패 알림 |

## Redesign

- `Map<string, DeferredRelocation>`의 프로젝트 ID를 호스트가 손실 없이 `i64`로 대응시킨다. 전체 세션의 예약 프로젝트를 `[i64]`로 한 번 스캔하고, 같은 세션에 예약이 있는지는 `session_holds`로 전달한다. 원소별 `forall` 사전조건은 없다.
- `throw new WireError(wire(...), text)`는 결과 코드로 바꾸고, 호스트가 코드를 오류 문구와 i18n 키에 대응시킨다.
- `try { recheck } catch (error) { fail(error) }`는 순서 있는 판정과 호출 실패 플래그로 표현한다. `fail`, `wireReason`, `wireLocal`, `deps.notify`, `Promise.resolve(commit).catch`는 호스트 처리다. `notify_kind`는 호스트 `wireReason` 문구에서 파생되는 한 비트이며 판정 오라클이 없어 포트 범위에서 제외했다.
- `expectFrom === undefined`와 `samePath` 비교는 `expect_present`와 `same_path`로 전달한다.
- `request.kind === 'rename-project'`는 `is_rename`으로 전달하며, 호스트는 이름 변경 시 `checkRelocateInside`를 건너뛴다.
- 대상 계산과 내부 경로 검사에서 발생한 예외는 각각 `target_ok`, `inside_ok`로 전달한다. 코드 3과 4에서 호스트가 호출의 원래 예외를 다시 던진다.
- `relocateBlocks(...).length`는 `blocks_count`로, 계획 ID 비교는 `plan_id_equal`로 전달한다.
- 예약 꺼내기부터 재검사와 `commit` 호출까지 `await`가 없다는 조건은 호스트 계약이다. 원문의 `commit`은 첫 `await` 전에 관리 점유를 설정한다.

## 입력 및 결과 인코딩

| 엔트리 | 입력 | `i64` 결과 |
| --- | --- | --- |
| `reserve_verdict` | `session_holds: bool`, 전체 세션의 `project_ids: [i64]`, 요청의 `entry_project: i64` | 0 예약, 1 같은 세션에 기존 예약 있음, 2 같은 프로젝트의 기존 예약 있음. 1이 우선이며 1과 2의 호스트 키와 문구는 `alreadyScheduled`로 같다. |
| `take_verdict` | `has_held: bool`, `turn_matches: bool`, `proceed: bool` | 0 예약 상태 유지, 1 예약 삭제만 수행, 2 예약 삭제 후 재검사. |
| `recheck_verdict` | `project_found`, `expect_present`, `same_path`, `is_rename`, `target_ok`, `inside_ok`는 `bool`, `blocks_count: i64`는 차단 목록 길이, `plan_id_equal: bool` | 0 통과, 1 `noProject`, 2 `changed`, 3 대상 계산 예외, 4 내부 경로 검사 예외(위치 변경만), 5 `blocked`, 6 `planChanged`. 앞선 실패가 우선한다. |

수기 Rust는 슬라이스를 `usize` 인덱스로 순회하며 인덱스를 `i64`로 확장하지 않는다(LMAPHE-S1). 엔트리의 `requires`는 길이 조건뿐이다. `blocks_count >= 0`은 차단 목록 길이의 범위다. 예약의 부재 전칭 조건은 `ensures`와 루프 불변식에 있다.

## 호스트 호출 순서

예약 시 세션 존재 여부와 예약 프로젝트 목록을 `reserve_verdict`에 전달하고, 결과 0에서만 삽입한다. turn 종료 시 `take_verdict`를 호출하고, 1과 2에서는 예약부터 삭제한다. 2에서만 다음 순서로 재검사한다. 각 단계에서 `recheck_verdict`에 현재까지 얻은 값과 이후 단계의 중립값(`target_ok=true`, `inside_ok=true`, `blocks_count=0`, `plan_id_equal=true`)을 전달한다. 첫 비영 코드에서 반환하고 이후 호출을 생략한다.

| 단계 | 호출과 판정에 전달하는 값 |
| --- | --- |
| A | `deps.project` → 프로젝트가 있고 `expectFrom`이 있을 때만 `samePath` → 존재·경로 플래그. |
| B | `workspaceRoot`, `dataDirectory`, `projects` → `planRenameTarget` 또는 `validateRelocateTarget` → `target_ok`. |
| C | `relocateScope` → 위치 변경이면 `dataDirectory`, `checkRelocateInside` → `inside_ok`. 이름 변경에서는 중립값을 유지한다. `relocateScope`에는 별도 판정 코드가 없다. |
| D | `relocateBlocks` → `blocks_count`. |
| E | `planIdOf` → `plan_id_equal`. 0이면 현재 scope와 대상으로 계획을 조립해 `commit`을 호출하고, 이름 변경 예약에서만 rename 옵션을 넘긴다. |

동기 실패는 즉시 알림으로 연결하고 commit Promise 거절은 거절 처리에서 알린다. 하네스는 반환 및 재예약 관측 지점을 기록하여 이 순서도 대조한다.

## 관측 범위와 알려진 차이

- KD-1. TypeScript judge의 `samePath`는 ASCII 경로에 대한 단순 문자열 동등 비교다. 실제 경로 정규화, 파일시스템 및 유니코드 비교는 호스트 범위다.
- KD-2. 대상·scope·Git 상태·plan ID는 스크립트 응답이다. commit과 알림은 가짜 호스트가 받고, 실제 UI 알림·현지화와 디스크 변경은 실행하지 않는다. 오라클은 호출 순서, commit의 계획 필드 및 rename 옵션, 전달한 오류 문구와 키, 재예약 결과를 비교한다.
- LMAPKF-C1의 완화는 필요 없었다. 예약 결과 0의 양방향 조건을 양쪽 백엔드가 증명했다. 보유 ID는 `[i64]`여서 문자열 집합 제약인 LMAPKJ-P1의 적용 대상이 아니며, 문구는 호스트에 있어 LMAPIW-P1의 적용 대상이 아니다.
- LMAPJE-P1, LMAPKR-P1, LMAPLG-P1은 bool 인자를 받는 작은 교차 오브젝트 호출의 타이밍 해석에 관련된다. 같은 프로세스의 수기/Pruv 수치를 smoke로만 기록한다.

## 실행

```sh
PRUVC_RS=/path/to/pruvc python3 bench/l3/relocdefer/run.py --seed 2026 --random 200 --perf --rounds 3
```

Node의 `stripTypeScriptTypes`, Rust, 그리고 LLVM 경로의 Clang이 필요하다. `--lair-copy DIR`에는 고정 커밋의 `src/` 트리를 담은 디렉터리를 준다. 기본값은 번들 안의 `lair-copy/`이며, 기본 사본이 없으면 지정 Lair 저장소에서 `git show`로 읽는다. Judge는 세 구간의 각 줄을 SHA-256으로 대조하고, 타입을 벗긴 뒤 케이스별로 새 Map에서 원문을 실행한다.

경계 입력은 예약 시퀀스 4개, 모든 꺼내기 조합 8개, 동기·비동기 commit 실패 2개, 재검사 플래그 128개 조합에 차단 개수 0·1·2를 적용한 384개다. 이후 시드 난수를 붙인다. 드라이버는 양쪽 백엔드에서 수기 및 생성 코드의 트레이스를 비교하고, 소스 변이 12개 각각을 검증 거부 또는 실행 차이로 판정한다. Smoke 셀은 보유 ID 200개를 끝까지 탐색하는 예약(M), 작은 재검사, 작은 예약 꺼내기다.

## Perf (PC Linux, REMEAS-11, K=5)

Measured 2026-12-06 on main 2437b2e7, perf mode of run.py (15 rounds); WSL 1-min load 3.0-3.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | reserve_M | 0.991 (0.979-0.994) | at or under hand |
| rs/rust | recheck_tiny | 0.993 (0.940-1.028) | noise band (under median) |
| rs/rust | take_tiny | 1.007 (0.936-1.045) | noise band (over median) |
| rs/llvm | reserve_M | 1.026 (1.003-1.030) | over hand in every run |
| rs/llvm | recheck_tiny | 1.510 (1.474-1.547) | over hand in every run |
| rs/llvm | take_tiny | 1.196 (1.165-1.212) | over hand in every run |
